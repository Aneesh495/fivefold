use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Cell, Color, Coord, Direction, RuleProfile, WinRule};
use fivefold_threat::is_legal_stone;

/// Fine-grained decomposition returned by `evaluate_tactical_v2`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TacticalEvalV2Breakdown {
    pub score_for_to_move_cp: i32,
    pub own_pattern_pressure_cp: i32,
    pub opp_pattern_pressure_cp: i32,
    pub connectivity_bridge_cp: i32,
    pub edge_damping_cp: i32,
    pub own_fork_threats: usize,
    pub opp_fork_threats: usize,
    pub renju_foul_trap_squares: usize,
}

/// Evaluates `board` for `to_move` under `profile` combining pattern pressure, geometric
/// connectivity bridges (knight jumps and two-step axis connections), Renju foul pressure,
/// and edge-proximity damping.
pub fn evaluate_tactical_v2(
    board: &mut Board,
    profile: &RuleProfile,
    to_move: Color,
) -> TacticalEvalV2Breakdown {
    let n = board.size();
    let opp = to_move.opponent();
    let own_rule = profile.win_rule_for(to_move);
    let opp_rule = profile.win_rule_for(opp);

    let mut own_p = 0i32;
    let mut opp_p = 0i32;
    let mut own_forks = 0usize;
    let mut opp_forks = 0usize;
    let mut foul_traps = 0usize;
    let mut edge_damping = 0i32;

    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            match board.get(coord) {
                Cell::Empty => {
                    if to_move == Color::Black
                        && profile.has_forbidden_moves(Color::Black)
                        && !is_legal_stone(board, profile, Color::Black, coord)
                    {
                        foul_traps += 1;
                    } else {
                        let s_own = board.cell_summary(coord, to_move);
                        own_p += score_summary_cp(s_own, own_rule);
                        if s_own.open_fours > 0
                            || (s_own.closed_fours >= 1 && s_own.open_threes >= 1)
                            || s_own.closed_fours >= 2
                        {
                            own_forks += 1;
                        }
                    }

                    if opp == Color::Black
                        && profile.has_forbidden_moves(Color::Black)
                        && !is_legal_stone(board, profile, Color::Black, coord)
                    {
                        foul_traps += 1;
                    } else {
                        let s_opp = board.cell_summary(coord, opp);
                        opp_p += score_summary_cp(s_opp, opp_rule);
                        if s_opp.open_fours > 0
                            || (s_opp.closed_fours >= 1 && s_opp.open_threes >= 1)
                            || s_opp.closed_fours >= 2
                        {
                            opp_forks += 1;
                        }
                    }
                }
                Cell::Stone(col) => {
                    let dr_edge = r.min(n - 1 - r);
                    let dc_edge = c.min(n - 1 - c);
                    let edge_dist = i32::from(dr_edge.min(dc_edge));
                    let bonus = (edge_dist.min(4)) * 3;
                    if col == to_move {
                        edge_damping += bonus;
                    } else {
                        edge_damping -= bonus;
                    }
                }
            }
        }
    }

    let connectivity_bridge_cp =
        score_bridges(board, to_move) - score_bridges(board, opp);

    // Weight attacker tempo slightly positively when holding equal or stronger threats.
    let score_for_to_move_cp =
        (own_p + own_p / 8) - opp_p + connectivity_bridge_cp + edge_damping;

    TacticalEvalV2Breakdown {
        score_for_to_move_cp,
        own_pattern_pressure_cp: own_p,
        opp_pattern_pressure_cp: opp_p,
        connectivity_bridge_cp,
        edge_damping_cp: edge_damping,
        own_fork_threats: own_forks,
        opp_fork_threats: opp_forks,
        renju_foul_trap_squares: foul_traps,
    }
}

fn score_summary_cp(s: &fivefold_core::CellPatternSummary, rule: WinRule) -> i32 {
    let mut pts = 0i32;
    let has_win = s.fives > 0 || (rule == WinRule::FiveOrMore && s.overlines > 0);
    if has_win {
        pts += 4_000;
    }
    pts += i32::from(s.open_fours) * 900;
    pts += i32::from(s.closed_fours) * 170;
    pts += i32::from(s.open_threes) * 135;
    pts += i32::from(s.closed_threes) * 28;
    pts += i32::from(s.open_twos) * 18;
    pts += i32::from(s.closed_twos) * 5;
    pts
}

fn score_bridges(board: &Board, color: Color) -> i32 {
    let n = board.size();
    let mut pts = 0i32;
    let knight_offsets: &[(i16, i16)] = &[
        (-2, -1),
        (-2, 1),
        (-1, -2),
        (-1, 2),
        (1, -2),
        (1, 2),
        (2, -1),
        (2, 1),
    ];

    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if board.get(coord) != Cell::Stone(color) {
                continue;
            }
            for dir in Direction::ALL {
                let (dr, dc) = dir.delta();
                if let Some(adj) = coord.step(dr, dc, 1, n) {
                    if board.get(adj) == Cell::Stone(color) {
                        pts += 14;
                    }
                }
                if let (Some(gap), Some(jump)) = (coord.step(dr, dc, 1, n), coord.step(dr, dc, 2, n)) {
                    if board.get(gap) == Cell::Empty && board.get(jump) == Cell::Stone(color) {
                        pts += 9;
                    }
                }
            }
            for &(kr, kc) in knight_offsets {
                if let Ok(kcoord) = Coord::checked(i16::from(r) + kr, i16::from(c) + kc, n) {
                    if board.get(kcoord) == Cell::Stone(color) {
                        pts += 4;
                    }
                }
            }
        }
    }
    pts / 2
}
