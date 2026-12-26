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

/// Exact D4 count for hypothetical colored square patterns with fixed
/// black and white inventories. Empty cells are the third label. These
/// patterns need not be reachable or legal game positions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColoredInventoryOrbitCount {
    pub effective_group_order: usize,
    pub fixed_counts: Vec<u128>,
    pub orbit_count: u128,
}

/// Each permutation cycle has one color. A two-dimensional generating
/// function counts fixed patterns with precisely the requested inventories.
/// Burnside gives the exact orbit count without enumerating 3^cells.
pub fn count_colored_inventory_orbits(
    size: u8,
    black: usize,
    white: usize,
) -> Option<ColoredInventoryOrbitCount> {
    if !(1..=7).contains(&size) { return None; }
    let cells = size as usize * size as usize;
    if black > cells || white > cells-black { return None; }
    let perms: BTreeSet<Vec<usize>> = Symmetry::ALL.iter().map(|sym| {
        (0..cells).map(|i| {
            let p = sym.apply(Coord::from_index(i,size),size);
            p.row as usize * size as usize + p.col as usize
        }).collect()
    }).collect();
    let group = perms.len();
    let mut fixed = Vec::new();
    for perm in perms {
        let mut seen = vec![false; cells];
        let mut dp = vec![vec![0_u128; white+1]; black+1];
        dp[0][0] = 1;
        for i in 0..cells {
            if seen[i] { continue; }
            let mut j = i;
            let mut weight = 0;
            while !seen[j] {
                seen[j] = true;
                weight += 1;
                j = perm[j];
            }
            let mut next = dp.clone(); // cycle empty
            for b in 0..=black {
                for w in 0..=white {
                    if b+weight <= black {
                        next[b+weight][w] += dp[b][w];
                    }
                    if w+weight <= white {
                        next[b][w+weight] += dp[b][w];
                    }
                }
            }
            dp = next;
        }
        fixed.push(dp[black][white]);
    }
    let sum: u128 = fixed.iter().sum();
    if sum % group as u128 != 0 { return None; }
    Some(ColoredInventoryOrbitCount {
        effective_group_order: group, fixed_counts: fixed, orbit_count: sum/group as u128,
    })
}

#[cfg(test)]
mod inventory_orbit_tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn colored_inventory_counts_match_direct_pattern_oracle() {
        for n in 1..=3_u8 {
            let cells = n as usize*n as usize;
            let mut classes: BTreeMap<(usize,usize), BTreeSet<Vec<u8>>> = BTreeMap::new();
            for raw in 0..3_usize.pow(cells as u32) {
                let mut value = raw;
                let colors: Vec<_> = (0..cells).map(|_| { let c = (value%3) as u8; value/=3; c }).collect();
                let b = colors.iter().filter(|&&x| x == 1).count();
                let w = colors.iter().filter(|&&x| x == 2).count();
                let transformed = |turns: usize, reflect: bool| {
                    let mut out = vec![0_u8; cells];
                    for (i,&color) in colors.iter().enumerate() {
                        let (mut r,mut c) = (i/n as usize,i%n as usize);
                        if reflect { c = n as usize-1-c; }
                        for _ in 0..turns { (r,c) = (c,n as usize-1-r); }
                        out[r*n as usize+c] = color;
                    }
                    out
                };
                let key = (0..4).flat_map(|t| [transformed(t,false),transformed(t,true)]).min().unwrap();
                classes.entry((b,w)).or_default().insert(key);
            }
            for ((b,w), keys) in classes {
                let count = count_colored_inventory_orbits(n,b,w).unwrap();
                assert_eq!(count.orbit_count, keys.len() as u128);
                assert_eq!(count.effective_group_order, if n == 1 {1} else {8});
            }
        }
        assert_eq!(count_colored_inventory_orbits(7,10,11).unwrap().orbit_count,
                   count_colored_inventory_orbits(7,11,10).unwrap().orbit_count);
        assert!(count_colored_inventory_orbits(0,0,0).is_none());
        assert!(count_colored_inventory_orbits(2,3,2).is_none());
    }
}
