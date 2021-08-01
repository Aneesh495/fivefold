use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Cell, Color, Coord, LinePattern, RuleProfile, WinRule};
use fivefold_threat::is_legal_stone;

/// Breakdown of classical static evaluation components (centipawn-like tactical units).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvalBreakdown {
    pub total_cp: i32,
    pub own_pattern_cp: i32,
    pub opp_pattern_cp: i32,
    pub tempo_cp: i32,
    pub synergy_cp: i32,
    pub positional_cp: i32,
    pub immediate_wins: usize,
    pub opp_immediate_wins: usize,
}

#[inline]
fn pattern_weight(p: LinePattern, win_rule: WinRule, is_side_to_move: bool) -> i32 {
    let base = match p {
        LinePattern::None => 0,
        LinePattern::One => 4,
        LinePattern::ClosedTwo => 18,
        LinePattern::OpenTwo => 75,
        LinePattern::ClosedThree => 95,
        LinePattern::OpenThree => 580,
        LinePattern::ClosedFour => 900,
        LinePattern::OpenFour => 6_500,
        LinePattern::DoubleFourInLine => 7_000,
        LinePattern::Five => 50_000,
        LinePattern::Overline => {
            if win_rule == WinRule::FiveOrMore {
                50_000
            } else {
                0
            }
        }
    };
    if is_side_to_move {
        base + base / 5
    } else {
        base
    }
}

/// Evaluates `board` statically from `to_move`'s perspective under `profile`.
pub fn evaluate_classical(board: &mut Board, profile: &RuleProfile, to_move: Color) -> EvalBreakdown {
    let n = board.size();
    let opp = to_move.opponent();
    let own_rule = profile.win_rule_for(to_move);
    let opp_rule = profile.win_rule_for(opp);
    let center = (i32::from(n) - 1) as f32 / 2.0;

    let mut own_pattern_cp = 0i32;
    let mut opp_pattern_cp = 0i32;
    let mut positional_cp = 0i32;
    let mut own_open_threes = 0i32;
    let mut own_closed_fours = 0i32;
    let mut own_open_fours = 0i32;
    let mut opp_open_threes = 0i32;
    let mut opp_closed_fours = 0i32;
    let mut opp_open_fours = 0i32;
    let mut immediate_wins = 0usize;
    let mut opp_immediate_wins = 0usize;

    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            match board.get(coord) {
                Cell::Stone(color) => {
                    let dr = (f32::from(r) - center).abs();
                    let dc = (f32::from(c) - center).abs();
                    let dist = dr.max(dc);
                    let pos_val = (14.0 - dist * 1.8).max(0.0) as i32;
                    if color == to_move {
                        positional_cp += pos_val;
                    } else {
                        positional_cp -= pos_val;
                    }
                }
                Cell::Empty => {
                    let s_own = board.cell_summary(coord, to_move).clone();
                    if s_own.fives > 0 || (own_rule == WinRule::FiveOrMore && s_own.overlines > 0) {
                        if is_legal_stone(board, profile, to_move, coord) {
                            immediate_wins += 1;
                            own_pattern_cp += 40_000;
                        }
                    } else if s_own.score > 4 {
                        let legal = !profile.has_forbidden_moves(to_move)
                            || to_move != Color::Black
                            || is_legal_stone(board, profile, to_move, coord);
                        if legal {
                            for &p in &s_own.per_axis {
                                own_pattern_cp += pattern_weight(p, own_rule, true) / 4;
                            }
                            if s_own.open_fours > 0 {
                                own_open_fours += 1;
                            }
                            if s_own.closed_fours > 0 {
                                own_closed_fours += 1;
                            }
                            if s_own.open_threes > 0 {
                                own_open_threes += 1;
                            }
                        }
                    }

                    let s_opp = board.cell_summary(coord, opp).clone();
                    if s_opp.fives > 0 || (opp_rule == WinRule::FiveOrMore && s_opp.overlines > 0) {
                        if is_legal_stone(board, profile, opp, coord) {
                            opp_immediate_wins += 1;
                            opp_pattern_cp += 36_000;
                        }
                    } else if s_opp.score > 4 {
                        let legal = !profile.has_forbidden_moves(opp)
                            || opp != Color::Black
                            || is_legal_stone(board, profile, opp, coord);
                        if legal {
                            for &p in &s_opp.per_axis {
                                opp_pattern_cp += pattern_weight(p, opp_rule, false) / 4;
                            }
                            if s_opp.open_fours > 0 {
                                opp_open_fours += 1;
                            }
                            if s_opp.closed_fours > 0 {
                                opp_closed_fours += 1;
                            }
                            if s_opp.open_threes > 0 {
                                opp_open_threes += 1;
                            }
                        }
                    }
                }
            }
        }
    }

    // Combo synergy and tempo evaluation.
    let mut synergy_cp = 0i32;
    if own_open_fours > 0 && opp_immediate_wins == 0 {
        synergy_cp += 12_000;
    }
    if own_closed_fours > 0 && own_open_threes > 0 && opp_immediate_wins == 0 {
        synergy_cp += 3_200;
    }
    if own_open_threes >= 2 && opp_immediate_wins == 0 && opp_closed_fours == 0 {
        synergy_cp += 1_400;
    }
    if opp_open_fours > 0 && immediate_wins == 0 {
        synergy_cp -= 14_000;
    }
    if opp_closed_fours >= 2 && immediate_wins == 0 {
        synergy_cp -= 5_000;
    }
    if opp_open_threes >= 2 && immediate_wins == 0 && own_closed_fours == 0 {
        synergy_cp -= 2_600;
    }

    let tempo_cp = 45; // First-move initiative in current turn.
    let total_cp = (own_pattern_cp - opp_pattern_cp + tempo_cp + synergy_cp + positional_cp)
        .clamp(-49_000, 49_000);

    EvalBreakdown {
        total_cp,
        own_pattern_cp,
        opp_pattern_cp,
        tempo_cp,
        synergy_cp,
        positional_cp,
        immediate_wins,
        opp_immediate_wins,
    }
}
