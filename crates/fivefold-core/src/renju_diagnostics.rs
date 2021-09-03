use serde::{Deserialize, Serialize};

use crate::board::Board;
use crate::coord::{Cell, Color, Coord, Direction};
use crate::profile::{RuleProfile, WinRule};
use crate::renju::{evaluate_black_move_renju, FoulKind, RenjuEvaluation};

/// Full-board Renju legality scan categorizing every empty square on a board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenjuBoardAudit {
    pub board_size: u8,
    pub total_empty: usize,
    pub legal_moves: usize,
    pub winning_fives: Vec<Coord>,
    pub win_precedence_overrides: Vec<Coord>,
    pub overlines: Vec<Coord>,
    pub double_fours: Vec<Coord>,
    pub real_double_threes: Vec<Coord>,
    pub apparent_only_double_threes: Vec<Coord>,
}

/// Recursively inspects a Black candidate move and records a human-readable trace of why
/// every straight-four promotion is legal or illegal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenjuPromotionWitness {
    pub candidate: Coord,
    pub algebraic: String,
    pub axis: Direction,
    pub promotion_square: Coord,
    pub promotion_algebraic: String,
    pub promotion_is_legal: bool,
    pub promotion_foul: Option<FoulKind>,
}

/// Performs a full-board Renju audit categorizing every empty intersection on `board`.
pub fn audit_renju_board(board: &mut Board, profile: &RuleProfile) -> RenjuBoardAudit {
    let n = board.size();
    let mut audit = RenjuBoardAudit {
        board_size: n,
        total_empty: 0,
        legal_moves: 0,
        winning_fives: Vec::new(),
        win_precedence_overrides: Vec::new(),
        overlines: Vec::new(),
        double_fours: Vec::new(),
        real_double_threes: Vec::new(),
        apparent_only_double_threes: Vec::new(),
    };

    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if board.get(coord) != Cell::Empty {
                continue;
            }
            audit.total_empty += 1;

            if !profile.has_forbidden_moves(Color::Black) {
                audit.legal_moves += 1;
                let s = board.cell_summary(coord, Color::Black);
                let wins = s.fives > 0
                    || (profile.win_rule_for(Color::Black) == WinRule::FiveOrMore
                        && s.overlines > 0);
                if wins {
                    audit.winning_fives.push(coord);
                }
                continue;
            }

            let eval: RenjuEvaluation = evaluate_black_move_renju(board, coord);
            if eval.is_legal {
                audit.legal_moves += 1;
                if eval.is_exact_five_win {
                    audit.winning_fives.push(coord);
                }
                if eval.win_precedence_override {
                    audit.win_precedence_overrides.push(coord);
                }
                if !eval.apparent_only_three_axes.is_empty() {
                    audit.apparent_only_double_threes.push(coord);
                }
            } else {
                match eval.foul {
                    Some(FoulKind::Overline) => audit.overlines.push(coord),
                    Some(FoulKind::DoubleFour) => audit.double_fours.push(coord),
                    Some(FoulKind::DoubleThree) => audit.real_double_threes.push(coord),
                    None => {}
                }
            }
        }
    }

    audit
}

/// Compares legal move sets between `Freestyle15`, `StandardSwap2`, and `RenjuRifDirect`
/// on the exact same stone configuration to highlight rule-sensitive divergence squares.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileDivergenceSummary {
    pub freestyle_winning_moves: Vec<Coord>,
    pub exact5_non_winning_overlines: Vec<Coord>,
    pub renju_forbidden_moves: Vec<Coord>,
    pub renju_apparent_3x3_legal_moves: Vec<Coord>,
}

pub fn compare_profile_legality_on_board(board: &mut Board) -> ProfileDivergenceSummary {
    let n = board.size();
    let mut freestyle_winning_moves = Vec::new();
    let mut exact5_non_winning_overlines = Vec::new();
    let mut renju_forbidden_moves = Vec::new();
    let mut renju_apparent_3x3_legal_moves = Vec::new();

    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if board.get(coord) != Cell::Empty {
                continue;
            }
            let sum = board.cell_summary(coord, Color::Black);
            if sum.fives > 0 || sum.overlines > 0 {
                freestyle_winning_moves.push(coord);
            }
            if sum.fives == 0 && sum.overlines > 0 {
                exact5_non_winning_overlines.push(coord);
            }
            let eval = evaluate_black_move_renju(board, coord);
            if !eval.is_legal {
                renju_forbidden_moves.push(coord);
            } else if !eval.apparent_only_three_axes.is_empty() {
                renju_apparent_3x3_legal_moves.push(coord);
            }
        }
    }

    ProfileDivergenceSummary {
        freestyle_winning_moves,
        exact5_non_winning_overlines,
        renju_forbidden_moves,
        renju_apparent_3x3_legal_moves,
    }
}
