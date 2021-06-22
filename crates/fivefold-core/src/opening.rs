use serde::{Deserialize, Serialize};

use crate::board::Board;
use crate::coord::{Cell, Color, Coord, Seat};
use crate::error::CoreError;
use crate::profile::{OpeningProtocol, RuleProfile};
use crate::renju::{evaluate_black_move_renju, is_black_forbidden_renju, FoulKind};

/// Choice made during Swap2 or Soosyrv swap decision phases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SwapDecision {
    TakeBlack,
    TakeWhite,
    PlaceTwoMore,
}

/// Reason a game ended.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WinReason {
    FiveInARow,
    OpponentFoul(FoulKind),
    Resignation,
}

/// Reason a game ended in a draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrawReason {
    BoardFull,
}

/// Terminal outcome of a completed game.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GameOutcome {
    Win {
        winner_color: Color,
        winner_seat: Seat,
        reason: WinReason,
        winning_line: Vec<Coord>,
    },
    Draw {
        reason: DrawReason,
    },
}

/// Explicit opening and play phase of a Fivefold game.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum OpeningPhase {
    Swap2Place1,
    Swap2Place2,
    Swap2Place3,
    Swap2FirstChoice,
    Swap2Place4,
    Swap2Place5,
    Swap2SecondChoice,
    SoosyrvMove1Center,
    SoosyrvMove2,
    SoosyrvMove3,
    SoosyrvSwap1,
    SoosyrvMove4,
    SoosyrvSwap2,
    SoosyrvPropose5,
    SoosyrvChoose5,
    NormalPlay,
    Finished(GameOutcome),
}

impl OpeningPhase {
    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Finished(_))
    }

    pub fn is_choice_phase(&self) -> bool {
        matches!(
            self,
            Self::Swap2FirstChoice
                | Self::Swap2SecondChoice
                | Self::SoosyrvSwap1
                | Self::SoosyrvSwap2
                | Self::SoosyrvPropose5
                | Self::SoosyrvChoose5
        )
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Swap2Place1 => "Swap2: Place Stone 1 (Black)",
            Self::Swap2Place2 => "Swap2: Place Stone 2 (White)",
            Self::Swap2Place3 => "Swap2: Place Stone 3 (Black)",
            Self::Swap2FirstChoice => "Swap2: Seat 2 Choice (Black / White / +2 Stones)",
            Self::Swap2Place4 => "Swap2: Place Stone 4 (White)",
            Self::Swap2Place5 => "Swap2: Place Stone 5 (Black)",
            Self::Swap2SecondChoice => "Swap2: Seat 1 Final Choice (Black / White)",
            Self::SoosyrvMove1Center => "Soosyrv-8: Place Move 1 at Center",
            Self::SoosyrvMove2 => "Soosyrv-8: Place Move 2 in 3x3 Box",
            Self::SoosyrvMove3 => "Soosyrv-8: Place Move 3 in 5x5 Box",
            Self::SoosyrvSwap1 => "Soosyrv-8: Seat 2 Optional Swap",
            Self::SoosyrvMove4 => "Soosyrv-8: Place Move 4 (White)",
            Self::SoosyrvSwap2 => "Soosyrv-8: Black Holder Optional Swap",
            Self::SoosyrvPropose5 => "Soosyrv-8: Propose up to 8 Fifth Moves",
            Self::SoosyrvChoose5 => "Soosyrv-8: White Selects Fifth Move",
            Self::NormalPlay => "Normal Play",
            Self::Finished(_) => "Finished",
        }
    }
}

/// Real action executed against a `GameState`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    PlaceStone { coord: Coord },
    SwapChoice { decision: SwapDecision },
    ProposeFifthMoves { candidates: Vec<Coord> },
    SelectFifthMove { coord: Coord },
    Resign { seat: Seat },
}

/// Snapshot stored in history for lossless undo across swaps and multi-stone opening steps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub ply: usize,
    pub action: Action,
    pub acting_seat: Seat,
    pub placed_color: Option<Color>,
    pub prev_phase: OpeningPhase,
    pub prev_black_seat: Seat,
    pub prev_white_seat: Seat,
    pub prev_active_seat: Seat,
    pub prev_to_move_color: Option<Color>,
    pub prev_proposed_fifth_moves: Vec<Coord>,
}

/// Complete game state including board, profile, opening phase, seat ownership, and history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameState {
    pub profile: RuleProfile,
    pub board: Board,
    pub phase: OpeningPhase,
    pub black_seat: Seat,
    pub white_seat: Seat,
    pub active_seat: Seat,
    pub to_move_color: Option<Color>,
    pub proposed_fifth_moves: Vec<Coord>,
    pub history: Vec<HistoryEntry>,
}

impl GameState {
    /// Starts a fresh game under `profile`.
    pub fn new(profile: RuleProfile) -> Result<Self, CoreError> {
        let board = Board::for_profile(&profile)?;
        let (phase, to_move_color) = match profile.opening_protocol {
            OpeningProtocol::Free => (OpeningPhase::NormalPlay, Some(Color::Black)),
            OpeningProtocol::Swap2 => (OpeningPhase::Swap2Place1, Some(Color::Black)),
            OpeningProtocol::Soosyrv8 => (OpeningPhase::SoosyrvMove1Center, Some(Color::Black)),
        };
        Ok(Self {
            profile,
            board,
            phase,
            black_seat: Seat::PlayerOne,
            white_seat: Seat::PlayerTwo,
            active_seat: Seat::PlayerOne,
            to_move_color,
            proposed_fifth_moves: Vec::new(),
            history: Vec::new(),
        })
    }

    #[inline]
    pub fn seat_for_color(&self, color: Color) -> Seat {
        match color {
            Color::Black => self.black_seat,
            Color::White => self.white_seat,
        }
    }

    #[inline]
    pub fn color_for_seat(&self, seat: Seat) -> Color {
        if seat == self.black_seat {
            Color::Black
        } else {
            Color::White
        }
    }

    #[inline]
    pub fn center_coord(&self) -> Coord {
        let mid = self.profile.board_size / 2;
        Coord::new(mid, mid)
    }

    /// Returns all legal stone-placement coordinates in the current phase (empty if in a choice phase
    /// or finished).
    pub fn legal_stone_coords(&mut self) -> Vec<Coord> {
        if self.phase.is_terminal() || self.phase.is_choice_phase() {
            return Vec::new();
        }
        let n = self.profile.board_size;
        let center = self.center_coord();
        let mut out = Vec::new();
        match self.phase {
            OpeningPhase::SoosyrvMove1Center => {
                if self.board.get(center) == Cell::Empty {
                    out.push(center);
                }
            }
            OpeningPhase::SoosyrvMove2 => {
                for r in 0..n {
                    for c in 0..n {
                        let coord = Coord::new(r, c);
                        if self.board.get(coord) == Cell::Empty && coord.chebyshev_dist(center) <= 1 {
                            out.push(coord);
                        }
                    }
                }
            }
            OpeningPhase::SoosyrvMove3 => {
                for r in 0..n {
                    for c in 0..n {
                        let coord = Coord::new(r, c);
                        if self.board.get(coord) == Cell::Empty && coord.chebyshev_dist(center) <= 2 {
                            out.push(coord);
                        }
                    }
                }
            }
            _ => {
                let color = self.to_move_color.unwrap_or(Color::Black);
                let check_renju = self.profile.has_forbidden_moves(color)
                    && matches!(self.phase, OpeningPhase::NormalPlay);
                for r in 0..n {
                    for c in 0..n {
                        let coord = Coord::new(r, c);
                        if self.board.get(coord) != Cell::Empty {
                            continue;
                        }
                        if check_renju && color == Color::Black && is_black_forbidden_renju(&mut self.board, coord) {
                            continue;
                        }
                        out.push(coord);
                    }
                }
            }
        }
        out
    }

    /// Returns all legal actions in the current phase (for SoosyrvPropose5, returns 1-move proposals
    /// as canonical discrete actions; multi-candidate proposals are also accepted by `apply_action`).
    pub fn legal_actions(&mut self) -> Vec<Action> {
        match &self.phase {
            OpeningPhase::Finished(_) => Vec::new(),
            OpeningPhase::Swap2FirstChoice => vec![
                Action::SwapChoice {
                    decision: SwapDecision::TakeBlack,
                },
                Action::SwapChoice {
                    decision: SwapDecision::TakeWhite,
                },
                Action::SwapChoice {
                    decision: SwapDecision::PlaceTwoMore,
                },
            ],
            OpeningPhase::Swap2SecondChoice
            | OpeningPhase::SoosyrvSwap1
            | OpeningPhase::SoosyrvSwap2 => vec![
                Action::SwapChoice {
                    decision: SwapDecision::TakeBlack,
                },
                Action::SwapChoice {
                    decision: SwapDecision::TakeWhite,
                },
            ],
            OpeningPhase::SoosyrvPropose5 => {
                let n = self.profile.board_size;
                let check_renju = self.profile.has_forbidden_moves(Color::Black);
                let mut actions = Vec::new();
                for r in 0..n {
                    for c in 0..n {
                        let coord = Coord::new(r, c);
                        if self.board.get(coord) != Cell::Empty {
                            continue;
                        }
                        if check_renju && is_black_forbidden_renju(&mut self.board, coord) {
                            continue;
                        }
                        actions.push(Action::ProposeFifthMoves {
                            candidates: vec![coord],
                        });
                    }
                }
                actions
            }
            OpeningPhase::SoosyrvChoose5 => self
                .proposed_fifth_moves
                .iter()
                .copied()
                .map(|coord| Action::SelectFifthMove { coord })
                .collect(),
            _ => self
                .legal_stone_coords()
                .into_iter()
                .map(|coord| Action::PlaceStone { coord })
                .collect(),
        }
    }

    /// Validates and executes `action`, advancing opening phase, seat mapping, and turn state.
    pub fn apply_action(&mut self, action: Action) -> Result<(), CoreError> {
        self.apply_action_internal(action, false)
    }

    /// Executes `action`, optionally converting a Renju foul into an immediate foul-loss outcome
    /// (used when replaying historical tournament records that ended by foul).
    pub fn apply_action_with_foul_loss(
        &mut self,
        action: Action,
        allow_foul_loss: bool,
    ) -> Result<(), CoreError> {
        self.apply_action_internal(action, allow_foul_loss)
    }

    fn apply_action_internal(
        &mut self,
        action: Action,
        allow_foul_loss: bool,
    ) -> Result<(), CoreError> {
        if self.phase.is_terminal() {
            return Err(CoreError::TerminalContinuation);
        }

        let snapshot = HistoryEntry {
            ply: self.history.len(),
            action: action.clone(),
            acting_seat: self.active_seat,
            placed_color: None,
            prev_phase: self.phase.clone(),
            prev_black_seat: self.black_seat,
            prev_white_seat: self.white_seat,
            prev_active_seat: self.active_seat,
            prev_to_move_color: self.to_move_color,
            prev_proposed_fifth_moves: self.proposed_fifth_moves.clone(),
        };

        match action {
            Action::Resign { seat } => {
                let winner_seat = seat.other();
                let winner_color = self.color_for_seat(winner_seat);
                self.phase = OpeningPhase::Finished(GameOutcome::Win {
                    winner_color,
                    winner_seat,
                    reason: WinReason::Resignation,
                    winning_line: Vec::new(),
                });
                self.to_move_color = None;
                self.history.push(snapshot);
                Ok(())
            }
            Action::SwapChoice { decision } => {
                self.apply_swap_choice(decision, snapshot)
            }
            Action::ProposeFifthMoves { candidates } => {
                self.apply_propose_fifth(candidates, snapshot)
            }
            Action::SelectFifthMove { coord } => {
                self.apply_select_fifth(coord, snapshot)
            }
            Action::PlaceStone { coord } => {
                self.apply_place_stone(coord, allow_foul_loss, snapshot)
            }
        }
    }

    fn apply_swap_choice(
        &mut self,
        decision: SwapDecision,
        snapshot: HistoryEntry,
    ) -> Result<(), CoreError> {
        match (&self.phase, decision) {
            (OpeningPhase::Swap2FirstChoice, SwapDecision::TakeBlack) => {
                self.black_seat = Seat::PlayerTwo;
                self.white_seat = Seat::PlayerOne;
                self.phase = OpeningPhase::NormalPlay;
                self.active_seat = self.white_seat;
                self.to_move_color = Some(Color::White);
            }
            (OpeningPhase::Swap2FirstChoice, SwapDecision::TakeWhite) => {
                self.black_seat = Seat::PlayerOne;
                self.white_seat = Seat::PlayerTwo;
                self.phase = OpeningPhase::NormalPlay;
                self.active_seat = self.white_seat;
                self.to_move_color = Some(Color::White);
            }
            (OpeningPhase::Swap2FirstChoice, SwapDecision::PlaceTwoMore) => {
                self.phase = OpeningPhase::Swap2Place4;
                self.active_seat = Seat::PlayerTwo;
                self.to_move_color = Some(Color::White);
            }
            (OpeningPhase::Swap2SecondChoice, SwapDecision::TakeBlack) => {
                self.black_seat = Seat::PlayerOne;
                self.white_seat = Seat::PlayerTwo;
                self.phase = OpeningPhase::NormalPlay;
                self.active_seat = self.white_seat;
                self.to_move_color = Some(Color::White);
            }
            (OpeningPhase::Swap2SecondChoice, SwapDecision::TakeWhite) => {
                self.black_seat = Seat::PlayerTwo;
                self.white_seat = Seat::PlayerOne;
                self.phase = OpeningPhase::NormalPlay;
                self.active_seat = self.white_seat;
                self.to_move_color = Some(Color::White);
            }
            (OpeningPhase::SoosyrvSwap1, SwapDecision::TakeBlack) => {
                self.black_seat = Seat::PlayerTwo;
                self.white_seat = Seat::PlayerOne;
                self.phase = OpeningPhase::SoosyrvMove4;
                self.active_seat = self.white_seat;
                self.to_move_color = Some(Color::White);
            }
            (OpeningPhase::SoosyrvSwap1, SwapDecision::TakeWhite) => {
                self.black_seat = Seat::PlayerOne;
                self.white_seat = Seat::PlayerTwo;
                self.phase = OpeningPhase::SoosyrvMove4;
                self.active_seat = self.white_seat;
                self.to_move_color = Some(Color::White);
            }
            (OpeningPhase::SoosyrvSwap2, SwapDecision::TakeBlack) => {
                // Active seat (current Black holder) keeps Black and proposes 5th moves.
                self.phase = OpeningPhase::SoosyrvPropose5;
                self.active_seat = self.black_seat;
                self.to_move_color = None;
            }
            (OpeningPhase::SoosyrvSwap2, SwapDecision::TakeWhite) => {
                // Active seat swaps to White; the other seat becomes Black and proposes 5th moves.
                std::mem::swap(&mut self.black_seat, &mut self.white_seat);
                self.phase = OpeningPhase::SoosyrvPropose5;
                self.active_seat = self.black_seat;
                self.to_move_color = None;
            }
            _ => {
                return Err(CoreError::WrongPhase {
                    action: format!("SwapChoice({decision:?})"),
                    phase: self.phase.clone(),
                });
            }
        }
        self.history.push(snapshot);
        Ok(())
    }

    fn apply_propose_fifth(
        &mut self,
        candidates: Vec<Coord>,
        snapshot: HistoryEntry,
    ) -> Result<(), CoreError> {
        if !matches!(self.phase, OpeningPhase::SoosyrvPropose5) {
            return Err(CoreError::WrongPhase {
                action: "ProposeFifthMoves".to_string(),
                phase: self.phase.clone(),
            });
        }
        if candidates.is_empty() || candidates.len() > 8 {
            return Err(CoreError::OpeningConstraint {
                coord: candidates.first().copied().unwrap_or(Coord::new(0, 0)),
                detail: format!(
                    "Soosyrv-8 requires 1 to 8 fifth-move candidates, got {}",
                    candidates.len()
                ),
            });
        }
        let n = self.profile.board_size;
        let check_renju = self.profile.has_forbidden_moves(Color::Black);
        let mut seen = Vec::with_capacity(candidates.len());
        for &c in &candidates {
            if c.row >= n || c.col >= n {
                return Err(CoreError::OutOfBounds {
                    coord: (i16::from(c.row), i16::from(c.col)),
                    board_size: n,
                });
            }
            if let Cell::Stone(occ) = self.board.get(c) {
                return Err(CoreError::OccupiedSquare {
                    coord: c,
                    occupant: occ,
                });
            }
            if seen.contains(&c) {
                return Err(CoreError::OpeningConstraint {
                    coord: c,
                    detail: "duplicate coordinate in fifth-move proposal".to_string(),
                });
            }
            if check_renju && is_black_forbidden_renju(&mut self.board, c) {
                return Err(CoreError::ForbiddenMove {
                    color: Color::Black,
                    coord: c,
                    reason: "proposed fifth move is forbidden for Black".to_string(),
                });
            }
            seen.push(c);
        }
        self.proposed_fifth_moves = candidates;
        self.phase = OpeningPhase::SoosyrvChoose5;
        self.active_seat = self.white_seat;
        self.to_move_color = None;
        self.history.push(snapshot);
        Ok(())
    }

    fn apply_select_fifth(
        &mut self,
        coord: Coord,
        mut snapshot: HistoryEntry,
    ) -> Result<(), CoreError> {
        if !matches!(self.phase, OpeningPhase::SoosyrvChoose5) {
            return Err(CoreError::WrongPhase {
                action: "SelectFifthMove".to_string(),
                phase: self.phase.clone(),
            });
        }
        if !self.proposed_fifth_moves.contains(&coord) {
            return Err(CoreError::OpeningConstraint {
                coord,
                detail: "selected fifth move was not in proposed candidates".to_string(),
            });
        }
        self.board.place_stone(coord, Color::Black)?;
        snapshot.placed_color = Some(Color::Black);
        self.proposed_fifth_moves.clear();
        self.phase = OpeningPhase::NormalPlay;
        self.active_seat = self.white_seat;
        self.to_move_color = Some(Color::White);
        self.history.push(snapshot);
        Ok(())
    }

    fn apply_place_stone(
        &mut self,
        coord: Coord,
        allow_foul_loss: bool,
        mut snapshot: HistoryEntry,
    ) -> Result<(), CoreError> {
        if self.phase.is_choice_phase() {
            return Err(CoreError::WrongPhase {
                action: format!("PlaceStone({coord})"),
                phase: self.phase.clone(),
            });
        }
        let n = self.profile.board_size;
        if coord.row >= n || coord.col >= n {
            return Err(CoreError::OutOfBounds {
                coord: (i16::from(coord.row), i16::from(coord.col)),
                board_size: n,
            });
        }
        if let Cell::Stone(occ) = self.board.get(coord) {
            return Err(CoreError::OccupiedSquare {
                coord,
                occupant: occ,
            });
        }

        let center = self.center_coord();
        match self.phase {
            OpeningPhase::SoosyrvMove1Center => {
                if coord != center {
                    return Err(CoreError::OpeningConstraint {
                        coord,
                        detail: format!(
                            "Soosyrv-8 move 1 must be played at board center {}",
                            center.to_algebraic(n)
                        ),
                    });
                }
            }
            OpeningPhase::SoosyrvMove2 => {
                if coord.chebyshev_dist(center) > 1 {
                    return Err(CoreError::OpeningConstraint {
                        coord,
                        detail: "Soosyrv-8 move 2 must be within the 3x3 zone around center"
                            .to_string(),
                    });
                }
            }
            OpeningPhase::SoosyrvMove3 => {
                if coord.chebyshev_dist(center) > 2 {
                    return Err(CoreError::OpeningConstraint {
                        coord,
                        detail: "Soosyrv-8 move 3 must be within the 5x5 zone around center"
                            .to_string(),
                    });
                }
            }
            _ => {}
        }

        let color = self.to_move_color.ok_or_else(|| CoreError::WrongPhase {
            action: format!("PlaceStone({coord})"),
            phase: self.phase.clone(),
        })?;

        if matches!(self.phase, OpeningPhase::NormalPlay)
            && self.profile.has_forbidden_moves(color)
            && color == Color::Black
        {
            let eval = evaluate_black_move_renju(&mut self.board, coord);
            if !eval.is_legal {
                let foul = eval.foul.unwrap_or(FoulKind::DoubleThree);
                if allow_foul_loss {
                    self.board.place_stone(coord, color)?;
                    snapshot.placed_color = Some(color);
                    let winner_color = color.opponent();
                    let winner_seat = self.seat_for_color(winner_color);
                    self.phase = OpeningPhase::Finished(GameOutcome::Win {
                        winner_color,
                        winner_seat,
                        reason: WinReason::OpponentFoul(foul),
                        winning_line: Vec::new(),
                    });
                    self.to_move_color = None;
                    self.history.push(snapshot);
                    return Ok(());
                } else {
                    return Err(CoreError::ForbiddenMove {
                        color,
                        coord,
                        reason: foul.label().to_string(),
                    });
                }
            }
        }

        self.board.place_stone(coord, color)?;
        snapshot.placed_color = Some(color);

        // Advance phase / check win in NormalPlay.
        match self.phase {
            OpeningPhase::Swap2Place1 => {
                self.phase = OpeningPhase::Swap2Place2;
                self.active_seat = Seat::PlayerOne;
                self.to_move_color = Some(Color::White);
            }
            OpeningPhase::Swap2Place2 => {
                self.phase = OpeningPhase::Swap2Place3;
                self.active_seat = Seat::PlayerOne;
                self.to_move_color = Some(Color::Black);
            }
            OpeningPhase::Swap2Place3 => {
                self.phase = OpeningPhase::Swap2FirstChoice;
                self.active_seat = Seat::PlayerTwo;
                self.to_move_color = None;
            }
            OpeningPhase::Swap2Place4 => {
                self.phase = OpeningPhase::Swap2Place5;
                self.active_seat = Seat::PlayerTwo;
                self.to_move_color = Some(Color::Black);
            }
            OpeningPhase::Swap2Place5 => {
                self.phase = OpeningPhase::Swap2SecondChoice;
                self.active_seat = Seat::PlayerOne;
                self.to_move_color = None;
            }
            OpeningPhase::SoosyrvMove1Center => {
                self.phase = OpeningPhase::SoosyrvMove2;
                self.active_seat = Seat::PlayerOne;
                self.to_move_color = Some(Color::White);
            }
            OpeningPhase::SoosyrvMove2 => {
                self.phase = OpeningPhase::SoosyrvMove3;
                self.active_seat = Seat::PlayerOne;
                self.to_move_color = Some(Color::Black);
            }
            OpeningPhase::SoosyrvMove3 => {
                self.phase = OpeningPhase::SoosyrvSwap1;
                self.active_seat = Seat::PlayerTwo;
                self.to_move_color = None;
            }
            OpeningPhase::SoosyrvMove4 => {
                self.phase = OpeningPhase::SoosyrvSwap2;
                self.active_seat = self.black_seat;
                self.to_move_color = None;
            }
            OpeningPhase::NormalPlay => {
                if self.board.is_winning_move(coord, color) {
                    let line = self.board.has_winning_line(color).unwrap_or_else(|| vec![coord]);
                    let winner_seat = self.seat_for_color(color);
                    self.phase = OpeningPhase::Finished(GameOutcome::Win {
                        winner_color: color,
                        winner_seat,
                        reason: WinReason::FiveInARow,
                        winning_line: line,
                    });
                    self.to_move_color = None;
                } else if self.board.is_full() {
                    self.phase = OpeningPhase::Finished(GameOutcome::Draw {
                        reason: DrawReason::BoardFull,
                    });
                    self.to_move_color = None;
                } else {
                    let next_color = color.opponent();
                    self.to_move_color = Some(next_color);
                    self.active_seat = self.seat_for_color(next_color);
                }
            }
            _ => {}
        }

        self.history.push(snapshot);
        Ok(())
    }

    /// Reverts the last applied action cleanly, restoring board stones, opening phase, and seat ownership.
    pub fn undo(&mut self) -> Result<HistoryEntry, CoreError> {
        let entry = self.history.pop().ok_or(CoreError::EmptyHistory)?;
        match &entry.action {
            Action::PlaceStone { coord } | Action::SelectFifthMove { coord } => {
                if entry.placed_color.is_some() {
                    let _ = self.board.remove_stone(*coord)?;
                }
            }
            Action::SwapChoice { .. } | Action::ProposeFifthMoves { .. } | Action::Resign { .. } => {}
        }
        self.phase = entry.prev_phase.clone();
        self.black_seat = entry.prev_black_seat;
        self.white_seat = entry.prev_white_seat;
        self.active_seat = entry.prev_active_seat;
        self.to_move_color = entry.prev_to_move_color;
        self.proposed_fifth_moves = entry.prev_proposed_fifth_moves.clone();
        Ok(entry)
    }
}
