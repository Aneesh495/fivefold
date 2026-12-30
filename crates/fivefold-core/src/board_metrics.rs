use std::collections::VecDeque;
use serde::{Deserialize, Serialize};

use crate::board::Board;
use crate::coord::{Cell, Color, Coord, Direction};

/// Connected orthogonal/diagonal stone component on `Board`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoneCluster {
    pub cluster_id: usize,
    pub color: Color,
    pub stones: Vec<Coord>,
    pub bounding_box: (Coord, Coord),
    pub perimeter_liberties: usize,
}

/// Influence heatmap cell computed via distance-decayed friendly/opponent stone fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InfluenceCell {
    pub coord: Coord,
    pub black_field: f32,
    pub white_field: f32,
    pub net_field: f32,
}

/// Full spatial summary of a position: clusters, extension frontier, and 2D influence field.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpatialBoardReport {
    pub board_size: u8,
    pub black_clusters: Vec<StoneCluster>,
    pub white_clusters: Vec<StoneCluster>,
    pub black_frontier: Vec<Coord>,
    pub white_frontier: Vec<Coord>,
    pub center_mass_black: Option<(f32, f32)>,
    pub center_mass_white: Option<(f32, f32)>,
    pub net_territorial_balance: f32,
    pub top_influence_squares: Vec<InfluenceCell>,
}

/// Computes connected 8-neighbor clusters for `target_color` on `board`.
pub fn find_stone_clusters(board: &Board, target_color: Color) -> Vec<StoneCluster> {
    let n = board.size();
    let mut visited = vec![false; (n as usize) * (n as usize)];
    let mut clusters = Vec::new();

    for r in 0..n {
        for c in 0..n {
            let start = Coord::new(r, c);
            let idx = start.to_index(n);
            if visited[idx] || board.get(start) != Cell::Stone(target_color) {
                continue;
            }
            let mut queue = VecDeque::new();
            let mut stones = Vec::new();
            let mut liberties = std::collections::HashSet::new();
            visited[idx] = true;
            queue.push_back(start);

            let (mut min_r, mut max_r, mut min_c, mut max_c) = (r, r, c, c);

            while let Some(cur) = queue.pop_front() {
                stones.push(cur);
                min_r = min_r.min(cur.row);
                max_r = max_r.max(cur.row);
                min_c = min_c.min(cur.col);
                max_c = max_c.max(cur.col);

                for dr in -1i16..=1 {
                    for dc in -1i16..=1 {
                        if dr == 0 && dc == 0 {
                            continue;
                        }
                        if let Ok(nb) = Coord::checked(i16::from(cur.row) + dr, i16::from(cur.col) + dc, n) {
                            let n_idx = nb.to_index(n);
                            match board.get(nb) {
                                Cell::Stone(col) if col == target_color && !visited[n_idx] => {
                                    visited[n_idx] = true;
                                    queue.push_back(nb);
                                }
                                Cell::Empty => {
                                    liberties.insert(nb);
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }

            clusters.push(StoneCluster {
                cluster_id: clusters.len(),
                color: target_color,
                stones,
                bounding_box: (Coord::new(min_r, min_c), Coord::new(max_r, max_c)),
                perimeter_liberties: liberties.len(),
            });
        }
    }
    clusters
}

/// Computes empty squares lying within distance 2 along the 4 axes from any `color` stone.
pub fn extension_frontier(board: &Board, color: Color) -> Vec<Coord> {
    let n = board.size();
    let mut marked = vec![false; (n as usize) * (n as usize)];
    let mut out = Vec::new();

    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if board.get(coord) != Cell::Stone(color) {
                continue;
            }
            for dir in Direction::ALL {
                let (dr, dc) = dir.delta();
                for step in [-2i16, -1, 1, 2] {
                    if let Some(nb) = coord.step(dr, dc, step, n) {
                        let idx = nb.to_index(n);
                        if !marked[idx] && board.get(nb) == Cell::Empty {
                            marked[idx] = true;
                            out.push(nb);
                        }
                    }
                }
            }
        }
    }
    out.sort();
    out
}

/// Evaluates an exponential influence diffusion field across all empty squares on `board`.
pub fn compute_influence_heatmap(board: &Board) -> Vec<InfluenceCell> {
    influence_heatmap_with_work(board).0
}

// A board has finitely many squared lattice distances. Memoize the exact
// scalar kernel, retaining the original per-color summation order and f32
// rounding. The work count records actual exponential evaluations.
fn influence_heatmap_with_work(board: &Board) -> (Vec<InfluenceCell>, usize) {
    let n = board.size();
    let max_delta = usize::from(n - 1);
    let mut kernel = vec![None; 2 * max_delta * max_delta + 1];
    let mut evaluations = 0usize;
    let mut weight = |d2: usize| -> f32 {
        *kernel[d2].get_or_insert_with(|| {
            evaluations += 1;
            (-(d2 as f32) / 5.5).exp()
        })
    };
    let mut black_stones = Vec::new();
    let mut white_stones = Vec::new();

    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            match board.get(coord) {
                Cell::Stone(Color::Black) => black_stones.push(coord),
                Cell::Stone(Color::White) => white_stones.push(coord),
                Cell::Empty => {}
            }
        }
    }

    let mut cells = Vec::new();
    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if board.get(coord) != Cell::Empty {
                continue;
            }
            let mut b_f = 0.0f32;
            let mut w_f = 0.0f32;
            for &bs in &black_stones {
                let dr = i32::from(coord.row) - i32::from(bs.row);
                let dc = i32::from(coord.col) - i32::from(bs.col);
                b_f += weight((dr * dr + dc * dc) as usize);
            }
            for &ws in &white_stones {
                let dr = i32::from(coord.row) - i32::from(ws.row);
                let dc = i32::from(coord.col) - i32::from(ws.col);
                w_f += weight((dr * dr + dc * dc) as usize);
            }
            cells.push(InfluenceCell {
                coord,
                black_field: b_f,
                white_field: w_f,
                net_field: b_f - w_f,
            });
        }
    }
    cells.sort_by(|a, b| {
        b.net_field
            .abs()
            .partial_cmp(&a.net_field.abs())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    (cells, evaluations)
}

fn center_of_mass(board: &Board, color: Color) -> Option<(f32, f32)> {
    let n = board.size();
    let (mut sr, mut sc, mut cnt) = (0.0f32, 0.0f32, 0usize);
    for r in 0..n {
        for c in 0..n {
            if board.get(Coord::new(r, c)) == Cell::Stone(color) {
                sr += f32::from(r);
                sc += f32::from(c);
                cnt += 1;
            }
        }
    }
    if cnt == 0 {
        None
    } else {
        Some((sr / (cnt as f32), sc / (cnt as f32)))
    }
}

/// Produces a full spatial analytics report for `board`.
pub fn analyze_board_spatial(board: &Board, top_k: usize) -> SpatialBoardReport {
    let black_clusters = find_stone_clusters(board, Color::Black);
    let white_clusters = find_stone_clusters(board, Color::White);
    let black_frontier = extension_frontier(board, Color::Black);
    let white_frontier = extension_frontier(board, Color::White);
    let mut heatmap = compute_influence_heatmap(board);
    let net_territorial_balance: f32 = heatmap.iter().map(|h| h.net_field).sum();
    if top_k > 0 && heatmap.len() > top_k {
        heatmap.truncate(top_k);
    }
    SpatialBoardReport {
        board_size: board.size(),
        black_clusters,
        white_clusters,
        black_frontier,
        white_frontier,
        center_mass_black: center_of_mass(board, Color::Black),
        center_mass_white: center_of_mass(board, Color::White),
        net_territorial_balance,
        top_influence_squares: heatmap,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::WinRule;

    // Literal prior computation: every stone-square pair performs exp.
    // Preserve its order and compare every field's IEEE-754 bits.
    fn literal(board: &Board) -> (Vec<InfluenceCell>, usize) {
        let n=board.size();
        let mut cells=Vec::new();
        let mut count=0;
        for r in 0..n {
            for c in 0..n {
                let coord=Coord::new(r,c);
                if board.get(coord)!=Cell::Empty { continue; }
                let mut fields=[0.0f32;2];
                for sr in 0..n {
                    for sc in 0..n {
                        let color=match board.get(Coord::new(sr,sc)) {
                            Cell::Stone(Color::Black)=>0,
                            Cell::Stone(Color::White)=>1,
                            Cell::Empty=>continue,
                        };
                        let dr=f32::from(r)-f32::from(sr);
                        let dc=f32::from(c)-f32::from(sc);
                        fields[color]+=(-(dr*dr+dc*dc)/5.5).exp();
                        count+=1;
                    }
                }
                cells.push(InfluenceCell { coord,black_field:fields[0],white_field:fields[1],
                    net_field:fields[0]-fields[1] });
            }
        }
        cells.sort_by(|a,b| b.net_field.abs().partial_cmp(&a.net_field.abs()).unwrap());
        (cells,count)
    }

    #[test]
    fn radial_kernel_reuse_preserves_all_heatmap_bits_and_reduces_exp_visits() {
        let (mut old_total,mut new_total,mut cell_total)=(0,0,0);
        for n in [9u8,15,19] {
            for seed in 0..24u64 {
                let mut board=Board::new(n,WinRule::FiveOrMore,WinRule::FiveOrMore).unwrap();
                for i in 0..usize::from(n)*usize::from(n) {
                    let v=((i as u64*1103515245+seed*12345)&0xffffffff)%13;
                    if v<4 {
                        let color=if v%2==0 {Color::Black} else {Color::White};
                        board.place_stone(Coord::from_index(i,n),color).unwrap();
                    }
                }
                let (expected,old)=literal(&board);
                let (actual,new)=influence_heatmap_with_work(&board);
                assert_eq!(actual.len(),expected.len());
                for (a,b) in actual.iter().zip(&expected) {
                    assert_eq!(a.coord,b.coord);
                    assert_eq!(a.black_field.to_bits(),b.black_field.to_bits());
                    assert_eq!(a.white_field.to_bits(),b.white_field.to_bits());
                    assert_eq!(a.net_field.to_bits(),b.net_field.to_bits());
                }
                assert!(new<=2*usize::from(n-1).pow(2)+1);
                old_total+=old;
                new_total+=new;
                cell_total+=actual.len();
            }
        }
        assert!(old_total>new_total*100);
        let empty=Board::new(15,WinRule::FiveOrMore,WinRule::FiveOrMore).unwrap();
        let (cells,work)=influence_heatmap_with_work(&empty);
        assert_eq!(cells.len(),225);
        assert_eq!(work,0);
        assert!(cells.iter().all(|c| c.net_field==0.0));
        println!("radial heatmap: {cell_total} exact cells across 72 boards, exp evaluations {old_total} -> {new_total}");
    }
}
