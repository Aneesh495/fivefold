use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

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

/// Diagnostic certificate for caller-supplied candidate squares under the
/// stabilizer of both the colored board and the candidate set. This does
/// not generate legal moves, establish opening legality, or prune search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateOrbitReport {
    pub stabilizer: Vec<Symmetry>,
    pub fixed_counts: Vec<usize>,
    pub orbits: Vec<Vec<Coord>>,
}

/// Returns no report for duplicate, occupied or out-of-bounds candidates.
/// Each orbit is sorted and represented by its lowest coordinate.
pub fn describe_candidate_orbits(board: &Board, candidates: &[Coord]) -> Option<CandidateOrbitReport> {
    let n = board.size();
    let mut available = BTreeSet::new();
    for &coord in candidates {
        if coord.row >= n || coord.col >= n || !board.get(coord).is_empty() || !available.insert(coord) {
            return None;
        }
    }
    let stabilizer: Vec<_> = find_board_stabilizers(board)
        .into_iter()
        .filter(|&sym| available.iter().all(|&coord| available.contains(&sym.apply(coord, n))))
        .collect();
    let fixed_counts = stabilizer.iter()
        .map(|&sym| available.iter().filter(|&&coord| sym.apply(coord, n) == coord).count())
        .collect::<Vec<_>>();
    let mut unseen = available;
    let mut orbits = Vec::new();
    while let Some(&first) = unseen.iter().next() {
        let orbit: BTreeSet<_> = stabilizer.iter().map(|&sym| sym.apply(first, n)).collect();
        for &coord in &orbit {
            unseen.remove(&coord);
        }
        orbits.push(orbit.into_iter().collect::<Vec<_>>());
    }
    // The identity is present and the two stabilizer conditions define a
    // subgroup. Burnside's fixed-point sum supplies a second count witness.
    debug_assert_eq!(fixed_counts.iter().sum::<usize>(), stabilizer.len() * orbits.len());
    Some(CandidateOrbitReport { stabilizer, fixed_counts, orbits })
}
