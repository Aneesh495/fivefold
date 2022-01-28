use serde::{Deserialize, Serialize};

use crate::board::Board;
use crate::coord::{Cell, Color, Coord, Symmetry};

/// Quadrant density and mirror symmetry statistics on a square Gomoku/Renju `Board`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuadrantBalanceReport {
    pub board_size: u8,
    pub nw_stones: usize,
    pub ne_stones: usize,
    pub sw_stones: usize,
    pub se_stones: usize,
    pub axis_center_stones: usize,
    pub stabilizer_symmetries: Vec<Symmetry>,
}

/// Composes two dihedral D4 symmetries (`second(first(coord))`) using exact group algebra.
pub fn compose_symmetries(first: Symmetry, second: Symmetry) -> Symmetry {
    let probe = Coord::new(1, 3);
    let target = second.apply(first.apply(probe, 15), 15);
    let probe2 = Coord::new(2, 6);
    let target2 = second.apply(first.apply(probe2, 15), 15);
    for sym in Symmetry::ALL {
        if sym.apply(probe, 15) == target && sym.apply(probe2, 15) == target2 {
            return sym;
        }
    }
    Symmetry::Identity
}

/// Verifies at runtime that `Symmetry::ALL` forms a closed finite group of order 8 under
/// `compose_symmetries` with every element possessing a right/left inverse.
pub fn verify_d4_group_axioms(board_size: u8) -> bool {
    for &a in &Symmetry::ALL {
        let inv = a.inverse();
        if compose_symmetries(a, inv) != Symmetry::Identity {
            return false;
        }
        if compose_symmetries(inv, a) != Symmetry::Identity {
            return false;
        }
        for &b in &Symmetry::ALL {
            let comp = compose_symmetries(a, b);
            for r in 0..board_size {
                for c in 0..board_size {
                    let pt = Coord::new(r, c);
                    if b.apply(a.apply(pt, board_size), board_size) != comp.apply(pt, board_size) {
                        return false;
                    }
                }
            }
        }
    }
    true
}

/// Computes the explicit subgroup of `Symmetry::ALL` leaving `board` pointwise identical
/// (matching both coordinates and stone colors).
pub fn find_board_stabilizers(board: &Board) -> Vec<Symmetry> {
    let n = board.size();
    let mut stabilizers = Vec::new();
    for &sym in &Symmetry::ALL {
        let mut identical = true;
        'scan: for r in 0..n {
            for c in 0..n {
                let src = Coord::new(r, c);
                let dst = sym.apply(src, n);
                if board.get(src) != board.get(dst) {
                    identical = false;
                    break 'scan;
                }
            }
        }
        if identical {
            stabilizers.push(sym);
        }
    }
    stabilizers
}

/// Summarizes stone distribution across quadrants around center `(N/2, N/2)` and lists
/// stabilizing D4 group elements.
pub fn analyze_quadrant_balance(board: &Board) -> QuadrantBalanceReport {
    let n = board.size();
    let mid = n / 2;
    let (mut nw, mut ne, mut sw, mut se, mut axis) = (0usize, 0usize, 0usize, 0usize, 0usize);

    for r in 0..n {
        for c in 0..n {
            if board.get(Coord::new(r, c)) == Cell::Empty {
                continue;
            }
            if r == mid || c == mid {
                axis += 1;
            }
            match (r.cmp(&mid), c.cmp(&mid)) {
                (std::cmp::Ordering::Less, std::cmp::Ordering::Less) => nw += 1,
                (std::cmp::Ordering::Less, std::cmp::Ordering::Greater) => ne += 1,
                (std::cmp::Ordering::Greater, std::cmp::Ordering::Less) => sw += 1,
                (std::cmp::Ordering::Greater, std::cmp::Ordering::Greater) => se += 1,
                _ => {}
            }
        }
    }

    QuadrantBalanceReport {
        board_size: n,
        nw_stones: nw,
        ne_stones: ne,
        sw_stones: sw,
        se_stones: se,
        axis_center_stones: axis,
        stabilizer_symmetries: find_board_stabilizers(board),
    }
}

/// Returns a transformed copy of all stones on `board` under `sym`.
pub fn transform_stones_list(board: &Board, sym: Symmetry) -> Vec<(Coord, Color)> {
    let n = board.size();
    let mut out = Vec::with_capacity(board.stone_count());
    for r in 0..n {
        for c in 0..n {
            let src = Coord::new(r, c);
            if let Cell::Stone(color) = board.get(src) {
                out.push((sym.apply(src, n), color));
            }
        }
    }
    out.sort_by_key(|&(c, col)| (c.row, c.col, col as u8));
    out
}
