use serde::{Deserialize, Serialize};

use crate::board::Board;
use crate::coord::{Cell, Color, Coord};
use crate::patterns::LinePattern;
use crate::profile::{RuleProfile, WinRule};
use crate::renju::evaluate_black_move_renju;

/// Named tactical motif detected at a candidate or occupied square.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotifKind {
    ImmediateWinningFive,
    UnstoppableOpenFour,
    ForkFourThree,
    DoubleFourFork,
    DoubleOpenThreeFork,
    ApparentDoubleThreeLegal,
    WinPrecedenceOverride,
    OverlineTrap,
    StrongDoubleTwoShape,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedMotif {
    pub coord: Coord,
    pub algebraic: String,
    pub color: Color,
    pub kind: MotifKind,
    pub description: String,
}

/// Scans `board` for high-signal tactical motifs for `color` under `profile`.
pub fn detect_board_motifs(
    board: &mut Board,
    profile: &RuleProfile,
    color: Color,
) -> Vec<DetectedMotif> {
    let n = board.size();
    let rule = profile.win_rule_for(color);
    let check_renju = profile.has_forbidden_moves(color) && color == Color::Black;
    let mut motifs = Vec::new();

    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if board.get(coord) != Cell::Empty {
                continue;
            }
            let summary = board.cell_summary(coord, color).clone();
            if summary.score < 25 {
                continue;
            }
            let alg = coord.to_algebraic(n);

            if check_renju {
                let eval = evaluate_black_move_renju(board, coord);
                if eval.win_precedence_override {
                    motifs.push(DetectedMotif {
                        coord,
                        algebraic: alg,
                        color,
                        kind: MotifKind::WinPrecedenceOverride,
                        description: "Exact-5 win overrides simultaneous Renju foul on another axis".to_string(),
                    });
                    continue;
                }
                if !eval.is_legal {
                    if let Some(foul) = eval.foul {
                        let kind = match foul {
                            crate::renju::FoulKind::Overline => MotifKind::OverlineTrap,
                            crate::renju::FoulKind::DoubleFour => MotifKind::DoubleFourFork,
                            crate::renju::FoulKind::DoubleThree => MotifKind::DoubleOpenThreeFork,
                        };
                        motifs.push(DetectedMotif {
                            coord,
                            algebraic: alg,
                            color,
                            kind,
                            description: format!("Renju Black forbidden {}", foul.label()),
                        });
                    }
                    continue;
                }
                if !eval.apparent_only_three_axes.is_empty() {
                    motifs.push(DetectedMotif {
                        coord,
                        algebraic: alg.clone(),
                        color,
                        kind: MotifKind::ApparentDoubleThreeLegal,
                        description: "Apparent 3x3 resolved as legal because a three cannot legally promote".to_string(),
                    });
                }
            }

            if summary.fives > 0 || (rule == WinRule::FiveOrMore && summary.overlines > 0) {
                motifs.push(DetectedMotif {
                    coord,
                    algebraic: alg,
                    color,
                    kind: MotifKind::ImmediateWinningFive,
                    description: format!("Completes immediate winning 5-in-a-row for {}", color.label()),
                });
            } else if summary.open_fours > 0 {
                motifs.push(DetectedMotif {
                    coord,
                    algebraic: alg,
                    color,
                    kind: MotifKind::UnstoppableOpenFour,
                    description: "Creates straight open four (.XXXX.)".to_string(),
                });
            } else if summary.total_fours >= 2 {
                motifs.push(DetectedMotif {
                    coord,
                    algebraic: alg,
                    color,
                    kind: MotifKind::DoubleFourFork,
                    description: "Creates double-four winning fork".to_string(),
                });
            } else if summary.closed_fours >= 1 && summary.open_threes >= 1 {
                motifs.push(DetectedMotif {
                    coord,
                    algebraic: alg,
                    color,
                    kind: MotifKind::ForkFourThree,
                    description: "Creates 4-3 forcing fork (closed four + open three)".to_string(),
                });
            } else if summary.open_threes >= 2 {
                motifs.push(DetectedMotif {
                    coord,
                    algebraic: alg,
                    color,
                    kind: MotifKind::DoubleOpenThreeFork,
                    description: "Creates double-three (3x3) threat fork".to_string(),
                });
            } else if summary.open_twos >= 2
                && summary
                    .per_axis
                    .iter()
                    .filter(|&&p| p == LinePattern::OpenTwo)
                    .count()
                    >= 2
            {
                motifs.push(DetectedMotif {
                    coord,
                    algebraic: alg,
                    color,
                    kind: MotifKind::StrongDoubleTwoShape,
                    description: "Strong intersecting double-two development square".to_string(),
                });
            }
        }
    }

    motifs.sort_by_key(|m| match m.kind {
        MotifKind::ImmediateWinningFive | MotifKind::WinPrecedenceOverride => 0,
        MotifKind::UnstoppableOpenFour | MotifKind::DoubleFourFork => 1,
        MotifKind::ForkFourThree => 2,
        MotifKind::ApparentDoubleThreeLegal | MotifKind::DoubleOpenThreeFork => 3,
        MotifKind::OverlineTrap => 4,
        MotifKind::StrongDoubleTwoShape => 5,
    });
    motifs
}
