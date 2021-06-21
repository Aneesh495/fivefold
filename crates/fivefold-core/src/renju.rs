use serde::{Deserialize, Serialize};

use crate::board::Board;
use crate::coord::{Cell, Color, Coord, Direction};
use crate::patterns::{LineClassification, LinePattern, LineWindow};

/// Specific RIF Renju foul category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FoulKind {
    Overline,
    DoubleFour,
    DoubleThree,
}

impl FoulKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Overline => "overline (6+ stones)",
            Self::DoubleFour => "double-four (4x4)",
            Self::DoubleThree => "double-three (3x3)",
        }
    }
}

/// Witness evidence explaining why a Black move is legal, winning, or forbidden under RIF Renju.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenjuEvaluation {
    pub coord: Coord,
    pub is_legal: bool,
    pub is_exact_five_win: bool,
    pub win_precedence_override: bool,
    pub foul: Option<FoulKind>,
    pub overline_axes: Vec<Direction>,
    pub four_axes: Vec<(Direction, u8)>,
    pub real_open_three_axes: Vec<Direction>,
    pub apparent_only_three_axes: Vec<Direction>,
    pub rejected_three_promotions: Vec<(Direction, Coord, FoulKind)>,
}

const MAX_RENJU_RECURSION_DEPTH: usize = 64;

/// Evaluates a candidate Black move at `coord` on `board` under full RIF Renju rules.
///
/// Mutates `board` temporarily and restores it before returning.
pub fn evaluate_black_move_renju(board: &mut Board, coord: Coord) -> RenjuEvaluation {
    evaluate_black_recursive(board, coord, 0)
}

/// Fast boolean check whether `coord` is a forbidden move for Black on `board`.
pub fn is_black_forbidden_renju(board: &mut Board, coord: Coord) -> bool {
    if board.get(coord) != Cell::Empty {
        return false;
    }
    let eval = evaluate_black_recursive(board, coord, 0);
    !eval.is_legal
}

fn evaluate_black_recursive(board: &mut Board, coord: Coord, depth: usize) -> RenjuEvaluation {
    let mut eval = RenjuEvaluation {
        coord,
        is_legal: true,
        is_exact_five_win: false,
        win_precedence_override: false,
        foul: None,
        overline_axes: Vec::new(),
        four_axes: Vec::new(),
        real_open_three_axes: Vec::new(),
        apparent_only_three_axes: Vec::new(),
        rejected_three_promotions: Vec::new(),
    };

    if board.get(coord) != Cell::Empty || depth >= MAX_RENJU_RECURSION_DEPTH {
        return eval;
    }

    // Place temporarily to evaluate exact lines and recursive promotions.
    if board.place_stone(coord, Color::Black).is_err() {
        return eval;
    }

    let n = board.size();
    let mut exact_five = false;
    let mut overline_axes = Vec::new();
    let mut four_axes = Vec::new();
    let mut total_fours: u8 = 0;
    let mut candidate_three_axes: Vec<(Direction, Vec<Coord>)> = Vec::new();

    for dir in Direction::ALL {
        let w = board.line_window(coord, dir, Color::Black);
        let run = w.contiguous_run_at(LineWindow::CENTER);
        if run == 5 {
            exact_five = true;
        } else if run >= 6 {
            overline_axes.push(dir);
        }

        // Classify fours and candidate open threes using the axis window centered at `coord`.
        let mut class = classify_placed_axis(w);
        if class.fours_count > 0 {
            total_fours = total_fours.saturating_add(class.fours_count);
            four_axes.push((dir, class.fours_count));
        }

        if class.pattern == LinePattern::OpenThree && !class.straight_four_promotion_offsets.is_empty() {
            let (dr, dc) = dir.delta();
            let mut promos = Vec::new();
            for off in class.straight_four_promotion_offsets.drain(..) {
                if let Some(q) = coord.step(dr, dc, i16::from(off), n) {
                    promos.push(q);
                }
            }
            if !promos.is_empty() {
                candidate_three_axes.push((dir, promos));
            }
        }
    }

    eval.overline_axes = overline_axes.clone();
    eval.four_axes = four_axes.clone();

    // RIF Rule of Precedence: an exact five on any axis wins immediately even if another axis
    // has an overline, 4x4, or 3x3.
    if exact_five {
        eval.is_exact_five_win = true;
        eval.is_legal = true;
        if !overline_axes.is_empty() || total_fours >= 2 || candidate_three_axes.len() >= 2 {
            eval.win_precedence_override = true;
        }
        let _ = board.remove_stone(coord);
        return eval;
    }

    // Overline check.
    if !overline_axes.is_empty() {
        eval.is_legal = false;
        eval.foul = Some(FoulKind::Overline);
        let _ = board.remove_stone(coord);
        return eval;
    }

    // Double-four check (includes single-line double-four).
    if total_fours >= 2 {
        eval.is_legal = false;
        eval.foul = Some(FoulKind::DoubleFour);
        let _ = board.remove_stone(coord);
        return eval;
    }

    // Recursive double-three check: an apparent open three is real iff at least one of its
    // straight-four promotion squares `q` is itself a legal Black move.
    let mut real_threes = Vec::new();
    for (dir, promos) in candidate_three_axes {
        let mut any_legal_promo = false;
        let mut rejected_here = Vec::new();
        for q in promos {
            let sub = evaluate_black_recursive(board, q, depth + 1);
            if sub.is_legal {
                any_legal_promo = true;
            } else if let Some(sub_foul) = sub.foul {
                rejected_here.push((dir, q, sub_foul));
            }
        }
        if any_legal_promo {
            real_threes.push(dir);
        } else {
            eval.apparent_only_three_axes.push(dir);
            eval.rejected_three_promotions.extend(rejected_here);
        }
    }

    eval.real_open_three_axes = real_threes;
    if eval.real_open_three_axes.len() >= 2 {
        eval.is_legal = false;
        eval.foul = Some(FoulKind::DoubleThree);
    }

    let _ = board.remove_stone(coord);
    eval
}

/// Classifies an axis when the center stone is already placed.
#[inline]
fn classify_placed_axis(w: LineWindow) -> LineClassification {
    w.classify_if_placed(crate::profile::WinRule::ExactlyFive)
}

/// Returns all legal squares for `color` on `board` under `profile` (for normal play).
pub fn legal_squares_for_color(board: &mut Board, color: Color, check_renju: bool) -> Vec<Coord> {
    let n = board.size();
    let mut out = Vec::new();
    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if board.get(coord) != Cell::Empty {
                continue;
            }
            if check_renju && color == Color::Black && is_black_forbidden_renju(board, coord) {
                continue;
            }
            out.push(coord);
        }
    }
    out
}
