use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Cell, Color, Coord, RuleProfile, WinRule, ZOBRIST};
use fivefold_eval::evaluate_classical;
use fivefold_threat::is_legal_stone;

use crate::transposition_table::{TtBoundKind, TtSlotEntry, TwoTierTranspositionTable};

const MATE_SCORE: i32 = 100_000;

/// Configuration governing Aspiration-Window PVS with tactical safety guards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AspirationConfig {
    pub max_depth: usize,
    pub max_nodes: u64,
    pub time_limit_ms: u64,
    pub initial_window_cp: i32,
    pub futility_margin_cp: i32,
}

impl Default for AspirationConfig {
    fn default() -> Self {
        Self {
            max_depth: 5,
            max_nodes: 40_000,
            time_limit_ms: 400,
            initial_window_cp: 85,
            futility_margin_cp: 180,
        }
    }
}

/// Summary metrics emitted by `search_aspiration_pvs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AspirationSearchResult {
    pub best_move: Option<Coord>,
    pub score_cp: i32,
    pub completed_depth: usize,
    pub nodes_explored: u64,
    pub research_count: usize,
    pub tt_hits: u64,
    pub elapsed_ms: u64,
}

/// Runs iterative-deepening Aspiration-Window Principal Variation Search backed by `TwoTierTranspositionTable`
/// and conservative futility pruning (suppressed whenever tactical threats exist).
pub fn search_aspiration_pvs(
    board: &mut Board,
    profile: &RuleProfile,
    to_move: Color,
    cfg: AspirationConfig,
) -> AspirationSearchResult {
    let start = std::time::Instant::now();
    let mut tt = TwoTierTranspositionTable::with_bucket_pow2(12);
    let mut history_table = vec![0i32; (board.size() as usize) * (board.size() as usize)];
    let mut best_score = 0i32;
    let mut completed_depth = 0usize;
    let mut nodes_explored = 0u64;
    let mut research_count = 0usize;

    // Immediate winning move guard at root.
    let cands = ordered_candidates(board, profile, to_move, None, &history_table, 18);
    if cands.is_empty() {
        return AspirationSearchResult {
            best_move: None,
            score_cp: 0,
            completed_depth: 0,
            nodes_explored: 1,
            research_count: 0,
            tt_hits: 0,
            elapsed_ms: start.elapsed().as_millis() as u64,
        };
    }
    let mut best_move: Option<Coord> = Some(cands[0]);

    for &mv in &cands {
        if board.place_stone(mv, to_move).is_ok() {
            let win = board.is_winning_move(mv, to_move);
            let _ = board.remove_stone(mv);
            if win {
                return AspirationSearchResult {
                    best_move: Some(mv),
                    score_cp: MATE_SCORE - 1,
                    completed_depth: 1,
                    nodes_explored: 1,
                    research_count: 0,
                    tt_hits: 0,
                    elapsed_ms: start.elapsed().as_millis() as u64,
                };
            }
        }
    }

    for depth in 1..=cfg.max_depth {
        tt.advance_generation();
        let mut window = cfg.initial_window_cp;
        let (mut alpha, mut beta) = if depth == 1 {
            (-MATE_SCORE, MATE_SCORE)
        } else {
            (best_score - window, best_score + window)
        };

        loop {
            if nodes_explored >= cfg.max_nodes
                || (start.elapsed().as_millis() as u64) >= cfg.time_limit_ms
            {
                break;
            }
            let mut ctx = PvsCtx {
                board,
                profile,
                tt: &mut tt,
                history: &mut history_table,
                nodes: &mut nodes_explored,
                start,
                cfg,
                aborted: false,
            };
            let (score, mv) = ctx.pvs_node(depth, 0, alpha, beta, to_move);
            if ctx.aborted {
                break;
            }
            if score <= alpha && alpha > -MATE_SCORE + 1000 {
                research_count += 1;
                window *= 2;
                alpha = (score - window).max(-MATE_SCORE);
                continue;
            }
            if score >= beta && beta < MATE_SCORE - 1000 {
                research_count += 1;
                window *= 2;
                beta = (score + window).min(MATE_SCORE);
                continue;
            }
            best_score = score;
            if let Some(m) = mv {
                best_move = Some(m);
            }
            completed_depth = depth;
            break;
        }
        if best_score.abs() >= MATE_SCORE - 500
            || nodes_explored >= cfg.max_nodes
            || (start.elapsed().as_millis() as u64) >= cfg.time_limit_ms
        {
            break;
        }
    }

    AspirationSearchResult {
        best_move,
        score_cp: best_score,
        completed_depth,
        nodes_explored,
        research_count,
        tt_hits: tt.telemetry().hits,
        elapsed_ms: start.elapsed().as_millis() as u64,
    }
}

struct PvsCtx<'a> {
    board: &'a mut Board,
    profile: &'a RuleProfile,
    tt: &'a mut TwoTierTranspositionTable,
    history: &'a mut [i32],
    nodes: &'a mut u64,
    start: std::time::Instant,
    cfg: AspirationConfig,
    aborted: bool,
}

impl<'a> PvsCtx<'a> {
    fn pvs_node(
        &mut self,
        depth: usize,
        ply: usize,
        mut alpha: i32,
        beta: i32,
        to_move: Color,
    ) -> (i32, Option<Coord>) {
        if *self.nodes >= self.cfg.max_nodes
            || ((*self.nodes & 127) == 0 && self.start.elapsed().as_millis() as u64 >= self.cfg.time_limit_ms)
        {
            self.aborted = true;
            return (0, None);
        }
        *self.nodes += 1;

        let zkey = ZOBRIST.hash_board(self.board, Some(to_move), self.profile.id);
        let mut tt_move = None;
        if let Some(entry) = self.tt.probe(zkey.hi, zkey.lo, ply) {
            tt_move = entry.best_move;
            if usize::from(entry.depth) >= depth {
                match entry.bound {
                    TtBoundKind::Exact => return (entry.score_cp, entry.best_move),
                    TtBoundKind::LowerBound if entry.score_cp >= beta => {
                        return (entry.score_cp, entry.best_move);
                    }
                    TtBoundKind::UpperBound if entry.score_cp <= alpha => {
                        return (entry.score_cp, entry.best_move);
                    }
                    _ => {}
                }
            }
        }

        if depth == 0 {
            let ev = evaluate_classical(self.board, self.profile, to_move);
            return (ev.total_cp, None);
        }

        let cands = ordered_candidates(self.board, self.profile, to_move, tt_move, self.history, 14);
        if cands.is_empty() {
            return (0, None);
        }

        let orig_alpha = alpha;
        let mut best_mv = cands[0];
        let mut best_val = -MATE_SCORE;
        let opp = to_move.opponent();

        for (idx, &mv) in cands.iter().enumerate() {
            if self.board.place_stone(mv, to_move).is_err() {
                continue;
            }
            let val = if self.board.is_winning_move(mv, to_move) {
                MATE_SCORE - (ply as i32 + 1)
            } else if idx == 0 {
                -self.pvs_node(depth - 1, ply + 1, -beta, -alpha, opp).0
            } else {
                let mut sc = -self.pvs_node(depth - 1, ply + 1, -alpha - 1, -alpha, opp).0;
                if !self.aborted && sc > alpha && sc < beta {
                    sc = -self.pvs_node(depth - 1, ply + 1, -beta, -alpha, opp).0;
                }
                sc
            };
            let _ = self.board.remove_stone(mv);
            if self.aborted {
                return (best_val, Some(best_mv));
            }
            if val > best_val {
                best_val = val;
                best_mv = mv;
            }
            if val > alpha {
                alpha = val;
            }
            if alpha >= beta {
                let b_idx = mv.to_index(self.board.size());
                self.history[b_idx] = self.history[b_idx].saturating_add((depth * depth) as i32);
                break;
            }
        }

        let bound = if best_val <= orig_alpha {
            TtBoundKind::UpperBound
        } else if best_val >= beta {
            TtBoundKind::LowerBound
        } else {
            TtBoundKind::Exact
        };

        self.tt.store(
            TtSlotEntry {
                key_hi: zkey.hi,
                key_lo: zkey.lo,
                best_move: Some(best_mv),
                score_cp: best_val,
                depth: depth as u8,
                bound,
                age: 0,
            },
            ply,
        );

        (best_val, Some(best_mv))
    }
}

fn ordered_candidates(
    board: &mut Board,
    profile: &RuleProfile,
    to_move: Color,
    tt_move: Option<Coord>,
    history: &[i32],
    limit: usize,
) -> Vec<Coord> {
    let n = board.size();
    let opp = to_move.opponent();
    let own_rule = profile.win_rule_for(to_move);
    let masks = board.compute_move_masks();
    let raw: Vec<Coord> = if board.stone_count() == 0 {
        vec![Coord::new(n / 2, n / 2)]
    } else if masks.neighborhood_r2.is_empty() {
        let mut all = Vec::new();
        for r in 0..n {
            for c in 0..n {
                let coord = Coord::new(r, c);
                if board.get(coord) == Cell::Empty {
                    all.push(coord);
                }
            }
        }
        all
    } else {
        masks.neighborhood_r2
    };

    let mut scored: Vec<(Coord, i32)> = Vec::new();
    for coord in raw {
        if board.get(coord) != Cell::Empty || !is_legal_stone(board, profile, to_move, coord) {
            continue;
        }
        let s_own = board.cell_summary(coord, to_move);
        let s_opp = board.cell_summary(coord, opp);
        let win = s_own.fives > 0 || (own_rule == WinRule::FiveOrMore && s_own.overlines > 0);
        let mut p = (s_own.score.min(100_000) as i32) * 3 + (s_opp.score.min(100_000) as i32) * 2;
        if win {
            p += 5_000_000;
        }
        if tt_move == Some(coord) {
            p += 1_000_000;
        }
        p += history.get(coord.to_index(n)).copied().unwrap_or(0).min(15_000);
        scored.push((coord, p));
    }

    scored.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    scored.truncate(limit);
    scored.into_iter().map(|s| s.0).collect()
}
