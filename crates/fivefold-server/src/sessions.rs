use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use fivefold_core::{
    evaluate_black_move_renju, Action, Cell, Color, Coord, GameOutcome, GameState, OpeningPhase,
    RuleProfile, Seat, ZOBRIST,
};
use fivefold_eval::{evaluate_classical, PolicyValueNet};
use fivefold_search::EngineAdvice;

use crate::dto::{
    EngineEvalKind, GameSnapshot, HistoryItemView, SessionMode, SessionWdl, StoneCellView,
};
use crate::puzzles::builtin_practice_puzzles;

pub struct GameSession {
    pub id: String,
    pub mode: SessionMode,
    pub human_seat: Seat,
    pub time_budget_ms: u64,
    pub seat1_eval: EngineEvalKind,
    pub seat2_eval: EngineEvalKind,
    pub state: GameState,
    pub root_zobrist_hex: String,
    pub last_advice: Option<EngineAdvice>,
    pub cancel_flag: Arc<AtomicBool>,
    pub wdl_counted: bool,
}

#[derive(Clone)]
pub struct AppState {
    pub sessions: Arc<RwLock<HashMap<String, GameSession>>>,
    pub session_wdl: Arc<RwLock<SessionWdl>>,
    pub model: Arc<PolicyValueNet>,
    pub next_id: Arc<AtomicU64>,
}

impl AppState {
    pub fn new(model: PolicyValueNet) -> Self {
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            session_wdl: Arc::new(RwLock::new(SessionWdl {
                player_one_wins: 0,
                player_two_wins: 0,
                draws: 0,
                black_wins: 0,
                white_wins: 0,
            })),
            model: Arc::new(model),
            next_id: Arc::new(AtomicU64::new(1)),
        }
    }

    pub fn create_session(
        &self,
        profile: RuleProfile,
        mode: SessionMode,
        human_seat: Seat,
        time_budget_ms: u64,
        seat1_eval: EngineEvalKind,
        seat2_eval: EngineEvalKind,
        puzzle_id: Option<String>,
    ) -> Result<GameSnapshot, String> {
        let mut state = GameState::new(profile).map_err(|e| e.to_string())?;
        if let Some(pid) = puzzle_id {
            let puzzles = builtin_practice_puzzles();
            let pz = puzzles
                .into_iter()
                .find(|p| p.puzzle_id == pid)
                .ok_or_else(|| format!("unknown puzzle_id '{pid}'"))?;
            let p_prof = RuleProfile::from_slug(&pz.profile_slug).map_err(|e| e.to_string())?;
            state = GameState::new(p_prof).map_err(|e| e.to_string())?;
            for (coord, color) in pz.stones {
                state.board.place_stone(coord, color).map_err(|e| e.to_string())?;
            }
            state.to_move_color = Some(pz.to_move);
            state.active_seat = state.seat_for_color(pz.to_move);
        }

        let id_num = self.next_id.fetch_add(1, Ordering::Relaxed);
        let id = format!("game-{id_num:04}");
        let root_zobrist_hex = ZOBRIST.hash_state(&state).to_hex();

        let mut sess = GameSession {
            id: id.clone(),
            mode,
            human_seat,
            time_budget_ms: time_budget_ms.clamp(50, 15_000),
            seat1_eval,
            seat2_eval,
            state,
            root_zobrist_hex,
            last_advice: None,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            wdl_counted: false,
        };

        let wdl = self.session_wdl.read().unwrap().clone();
        let snap = build_snapshot(&mut sess, wdl);
        self.sessions.write().unwrap().insert(id, sess);
        Ok(snap)
    }

    pub fn record_outcome_if_finished(&self, sess: &mut GameSession) {
        if sess.wdl_counted {
            return;
        }
        if let OpeningPhase::Finished(outcome) = &sess.state.phase {
            let mut wdl = self.session_wdl.write().unwrap();
            match outcome {
                GameOutcome::Win {
                    winner_color,
                    winner_seat,
                    ..
                } => {
                    if *winner_seat == Seat::PlayerOne {
                        wdl.player_one_wins += 1;
                    } else {
                        wdl.player_two_wins += 1;
                    }
                    if *winner_color == Color::Black {
                        wdl.black_wins += 1;
                    } else {
                        wdl.white_wins += 1;
                    }
                }
                GameOutcome::Draw { .. } => {
                    wdl.draws += 1;
                }
            }
            sess.wdl_counted = true;
        }
    }
}

pub fn build_snapshot(sess: &mut GameSession, session_wdl: SessionWdl) -> GameSnapshot {
    let n = sess.state.profile.board_size;
    let check_renju = sess.state.profile.has_forbidden_moves(Color::Black)
        && matches!(sess.state.phase, OpeningPhase::NormalPlay)
        && sess.state.to_move_color == Some(Color::Black);

    let mut cells = Vec::with_capacity((n as usize) * (n as usize));
    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            let cell = sess.state.board.get(coord);
            let (forbidden, foul_label) = if cell == Cell::Empty && check_renju {
                let ev = evaluate_black_move_renju(&mut sess.state.board, coord);
                if !ev.is_legal {
                    (true, ev.foul.map(|f| f.label().to_string()))
                } else {
                    (false, None)
                }
            } else {
                (false, None)
            };
            cells.push(StoneCellView {
                row: r,
                col: c,
                algebraic: coord.to_algebraic(n),
                color: cell.color(),
                forbidden_for_black: forbidden,
                foul_label,
            });
        }
    }

    let last_move = sess.state.history.iter().rev().find_map(|h| match &h.action {
        Action::PlaceStone { coord } | Action::SelectFifthMove { coord } => Some(*coord),
        _ => None,
    });

    let history: Vec<HistoryItemView> = sess
        .state
        .history
        .iter()
        .map(|h| {
            let label = match &h.action {
                Action::PlaceStone { coord } => format!(
                    "{}: {}",
                    h.placed_color.map(|c| c.label()).unwrap_or("Stone"),
                    coord.to_algebraic(n)
                ),
                Action::SwapChoice { decision } => format!("{}: {:?}", h.acting_seat.label(), decision),
                Action::ProposeFifthMoves { candidates } => {
                    let list: Vec<String> = candidates.iter().map(|c| c.to_algebraic(n)).collect();
                    format!("Propose 5th: {}", list.join(", "))
                }
                Action::SelectFifthMove { coord } => format!("Select 5th: {}", coord.to_algebraic(n)),
                Action::Resign { seat } => format!("{} resigned", seat.label()),
            };
            HistoryItemView {
                ply: h.ply + 1,
                acting_seat: h.acting_seat,
                placed_color: h.placed_color,
                label,
                action: h.action.clone(),
            }
        })
        .collect();

    let outcome = match &sess.state.phase {
        OpeningPhase::Finished(o) => Some(o.clone()),
        _ => None,
    };

    let classical_eval = sess
        .state
        .to_move_color
        .map(|c| evaluate_classical(&mut sess.state.board, &sess.state.profile, c));

    let state_zobrist_hex = ZOBRIST.hash_state(&sess.state).to_hex();

    GameSnapshot {
        session_id: sess.id.clone(),
        mode: sess.mode,
        human_seat: sess.human_seat,
        time_budget_ms: sess.time_budget_ms,
        seat1_eval: sess.seat1_eval,
        seat2_eval: sess.seat2_eval,
        profile: sess.state.profile.clone(),
        phase: sess.state.phase.clone(),
        phase_label: sess.state.phase.label().to_string(),
        black_seat: sess.state.black_seat,
        white_seat: sess.state.white_seat,
        active_seat: sess.state.active_seat,
        to_move_color: sess.state.to_move_color,
        root_zobrist_hex: sess.root_zobrist_hex.clone(),
        state_zobrist_hex,
        board_size: n,
        stone_count: sess.state.board.stone_count(),
        cells,
        last_move,
        proposed_fifth_moves: sess.state.proposed_fifth_moves.clone(),
        outcome,
        history,
        classical_eval,
        last_advice: sess.last_advice.clone(),
        session_wdl,
        cancelled: sess.cancel_flag.load(Ordering::Relaxed),
    }
}
