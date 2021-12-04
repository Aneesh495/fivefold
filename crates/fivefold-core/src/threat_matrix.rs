use std::collections::HashMap;
use serde::{Deserialize, Serialize};

use crate::board::Board;
use crate::coord::{Cell, Color, Coord, Direction};
use crate::patterns::LinePattern;
use crate::profile::{RuleProfile, WinRule};
use crate::renju::evaluate_black_move_renju;

/// Per-axis pattern summary when testing `color` placing a stone at `coord`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AxisThreatCell {
    pub axis: u8,
    pub pattern: LinePattern,
    pub creates_winning_five: bool,
    pub creates_straight_four: bool,
    pub creates_four: bool,
    pub creates_open_three: bool,
    pub renju_forbidden_three: bool,
}

/// Complete bidirectional tactical summary of an empty square for both players.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellThreatProfile {
    pub coord: Coord,
    pub algebraic: String,
    pub black_score: i32,
    pub white_score: i32,
    pub black_legal: bool,
    pub black_axes: Vec<AxisThreatCell>,
    pub white_axes: Vec<AxisThreatCell>,
    pub dual_purpose_weight: i32,
}

/// Full-board tactical threat census across all empty candidate squares.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreatMatrix {
    pub board_size: u8,
    pub profile_slug: String,
    pub black_winning_moves: Vec<Coord>,
    pub white_winning_moves: Vec<Coord>,
    pub black_fours: Vec<Coord>,
    pub white_fours: Vec<Coord>,
    pub black_open_threes: Vec<Coord>,
    pub white_open_threes: Vec<Coord>,
    pub black_forbidden_squares: Vec<Coord>,
    pub top_intersections: Vec<CellThreatProfile>,
}

/// Scans every empty cell on `board` under `profile` and produces a sorted `ThreatMatrix`.
pub fn build_threat_matrix(
    board: &mut Board,
    profile: &RuleProfile,
    limit: usize,
) -> ThreatMatrix {
    let n = board.size();
    let mut black_winning = Vec::new();
    let mut white_winning = Vec::new();
    let mut black_fours = Vec::new();
    let mut white_fours = Vec::new();
    let mut black_threes = Vec::new();
    let mut white_threes = Vec::new();
    let mut black_forbidden = Vec::new();
    let mut profiles = Vec::new();

    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if board.get(coord) != Cell::Empty {
                continue;
            }
            let b_prof = inspect_color_at(board, profile, coord, Color::Black);
            let w_prof = inspect_color_at(board, profile, coord, Color::White);

            if !b_prof.legal {
                black_forbidden.push(coord);
            } else {
                if b_prof.winning_five {
                    black_winning.push(coord);
                }
                if b_prof.any_four {
                    black_fours.push(coord);
                }
                if b_prof.any_open_three {
                    black_threes.push(coord);
                }
            }

            if w_prof.winning_five {
                white_winning.push(coord);
            }
            if w_prof.any_four {
                white_fours.push(coord);
            }
            if w_prof.any_open_three {
                white_threes.push(coord);
            }

            if b_prof.score > 0 || w_prof.score > 0 || !b_prof.legal {
                let dual = (b_prof.score.max(0)) + (w_prof.score.max(0));
                profiles.push(CellThreatProfile {
                    coord,
                    algebraic: coord.to_algebraic(n),
                    black_score: b_prof.score,
                    white_score: w_prof.score,
                    black_legal: b_prof.legal,
                    black_axes: b_prof.axes,
                    white_axes: w_prof.axes,
                    dual_purpose_weight: dual,
                });
            }
        }
    }

    profiles.sort_by(|a, b| {
        b.dual_purpose_weight
            .cmp(&a.dual_purpose_weight)
            .then_with(|| a.coord.cmp(&b.coord))
    });
    if limit > 0 {
        profiles.truncate(limit);
    }

    ThreatMatrix {
        board_size: n,
        profile_slug: profile.slug.clone(),
        black_winning_moves: black_winning,
        white_winning_moves: white_winning,
        black_fours,
        white_fours,
        black_open_threes: black_threes,
        white_open_threes: white_threes,
        black_forbidden_squares: black_forbidden,
        top_intersections: profiles,
    }
}

struct ColorSquareInfo {
    legal: bool,
    winning_five: bool,
    any_four: bool,
    any_open_three: bool,
    score: i32,
    axes: Vec<AxisThreatCell>,
}

fn inspect_color_at(
    board: &mut Board,
    profile: &RuleProfile,
    coord: Coord,
    color: Color,
) -> ColorSquareInfo {
    let renju_res = if color == Color::Black && profile.has_forbidden_moves(Color::Black) {
        Some(evaluate_black_move_renju(board, coord))
    } else {
        None
    };

    let legal = renju_res.as_ref().map_or(true, |r| r.is_legal);
    let summary = board.cell_summary(coord, color).clone();
    let win_rule = profile.win_rule_for(color);

    let mut winning_five = false;
    let mut any_four = false;
    let mut any_open_three = false;
    let mut axes = Vec::with_capacity(4);

    for (idx, &_dir) in Direction::ALL.iter().enumerate() {
        let pat = summary.per_axis[idx];
        let win = match win_rule {
            WinRule::FiveOrMore => pat == LinePattern::Five || pat == LinePattern::Overline,
            WinRule::ExactlyFive => pat == LinePattern::Five,
        };
        let sf = pat == LinePattern::OpenFour;
        let four = sf || pat == LinePattern::ClosedFour || pat == LinePattern::DoubleFourInLine;
        let three = pat == LinePattern::OpenThree;
        if win {
            winning_five = true;
        }
        if four {
            any_four = true;
        }
        if three {
            any_open_three = true;
        }
        axes.push(AxisThreatCell {
            axis: idx as u8,
            pattern: pat,
            creates_winning_five: win,
            creates_straight_four: sf,
            creates_four: four,
            creates_open_three: three,
            renju_forbidden_three: !legal
                && renju_res
                    .as_ref()
                    .map_or(false, |r| r.real_open_three_axes.contains(&Direction::ALL[idx])),
        });
    }

    let score_i32 = summary.score.min(i32::MAX as u32) as i32;
    ColorSquareInfo {
        legal,
        winning_five,
        any_four,
        any_open_three,
        score: if legal { score_i32 } else { -1 },
        axes,
    }
}

/// Computes pairwise pattern-frequency histogram across all empty candidate squares on `board`.
pub fn pattern_histogram(board: &Board, color: Color) -> HashMap<LinePattern, usize> {
    let mut map = HashMap::new();
    let n = board.size();
    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if board.get(coord) != Cell::Empty {
                continue;
            }
            let s = board.cell_summary(coord, color);
            for pat in s.per_axis {
                *map.entry(pat).or_insert(0) += 1;
            }
        }
    }
    map
}
