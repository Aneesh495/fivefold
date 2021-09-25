use serde::{Deserialize, Serialize};

use fivefold_core::{Board, BoardGeometry, Cell, Color, Coord, RuleProfile};
use fivefold_threat::is_legal_stone;

/// Tactical shape, connectivity, and Renju foul-pressure breakdown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShapeAndFoulMetrics {
    pub own_bridges: usize,
    pub opp_bridges: usize,
    pub own_live_window_potential: i32,
    pub opp_live_window_potential: i32,
    pub black_forbidden_pressure_count: usize,
    pub shape_cp: i32,
}

/// Evaluates knight/diagonal bridge connectivity, live-window potential, and Renju Black
/// foul-trap pressure around existing stone clusters.
pub fn evaluate_shape_and_foul_pressure(
    board: &mut Board,
    profile: &RuleProfile,
    to_move: Color,
) -> ShapeAndFoulMetrics {
    let n = board.size();
    let opp = to_move.opponent();
    let geom = BoardGeometry::for_size(n);
    let masks = board.compute_move_masks();

    let mut own_bridges = 0usize;
    let mut opp_bridges = 0usize;

    // Count diagonal & knight-jump friendly bridges among placed stones.
    for &pt in &masks.occupied {
        let Some(col) = board.get(pt).color() else {
            continue;
        };
        let mut local_bridges = 0usize;
        for &(dr, dc) in &[(1i16, 2i16), (2, 1), (-1, 2), (-2, 1), (2, 2), (2, -2)] {
            if let Some(nb) = pt.step(dr, dc, 1, n) {
                if board.get(nb) == Cell::Stone(col) {
                    local_bridges += 1;
                }
            }
        }
        if col == to_move {
            own_bridges += local_bridges;
        } else {
            opp_bridges += local_bridges;
        }
    }

    let mut own_live = 0i32;
    let mut opp_live = 0i32;
    let mut black_forbidden_pressure = 0usize;
    let check_renju_black = profile.has_forbidden_moves(Color::Black);

    for &empty in &masks.neighborhood_r2 {
        own_live += geom.live_window_degree(board, empty, to_move) as i32;
        opp_live += geom.live_window_degree(board, empty, opp) as i32;
        if check_renju_black && !is_legal_stone(board, profile, Color::Black, empty) {
            black_forbidden_pressure += 1;
        }
    }

    let foul_cp = if check_renju_black {
        let p = (black_forbidden_pressure as i32) * 35;
        if to_move == Color::Black {
            -p
        } else {
            p
        }
    } else {
        0
    };

    let shape_cp = ((own_bridges as i32) - (opp_bridges as i32)) * 22
        + ((own_live - opp_live) * 3)
        + foul_cp;

    ShapeAndFoulMetrics {
        own_bridges,
        opp_bridges,
        own_live_window_potential: own_live,
        opp_live_window_potential: opp_live,
        black_forbidden_pressure_count: black_forbidden_pressure,
        shape_cp,
    }
}
