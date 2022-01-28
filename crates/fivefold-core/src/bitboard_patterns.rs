use serde::{Deserialize, Serialize};

use crate::board::Board;
use crate::coord::{Cell, Color, Coord, Direction};
use crate::patterns::LinePattern;

/// Fine-grained line anatomy extracted along a single axis for candidate evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AxisAnatomy {
    pub direction: Direction,
    pub left_contiguous: u8,
    pub right_contiguous: u8,
    pub left_jump_stones: u8,
    pub right_jump_stones: u8,
    pub total_contiguous_if_placed: u8,
    pub available_span_before_block: u8,
    pub pattern: LinePattern,
}

/// Complete 4-axis geometric inspection of square `coord` for `color`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SquareGeometryInspection {
    pub coord: Coord,
    pub algebraic: String,
    pub color: Color,
    pub axes: Vec<AxisAnatomy>,
    pub longest_run_if_placed: u8,
    pub active_dead_axes: usize,
    pub fork_candidate: bool,
}

/// Inspects exact ray distances, jump extensions, dead-span suppression, and contiguous run
/// lengths on `board` around `coord` for `color`.
pub fn inspect_square_geometry(board: &Board, coord: Coord, color: Color) -> SquareGeometryInspection {
    let n = board.size();
    let summary_axes = board.classify_candidate(coord, color);
    let mut axes = Vec::with_capacity(4);
    let mut longest_run = 1u8;
    let mut active_dead_axes = 0usize;
    let mut threatening_axes = 0usize;

    for (idx, &dir) in Direction::ALL.iter().enumerate() {
        let (dr, dc) = dir.delta();
        let (left_c, left_j, left_span) = scan_ray(board, coord, -dr, -dc, color, n);
        let (right_c, right_j, right_span) = scan_ray(board, coord, dr, dc, color, n);
        let total_contig = 1 + left_c + right_c;
        let total_span = 1 + left_span + right_span;
        longest_run = longest_run.max(total_contig);
        if total_span < 5 {
            active_dead_axes += 1;
        }
        let pat = summary_axes[idx].pattern;
        if matches!(
            pat,
            LinePattern::OpenThree
                | LinePattern::ClosedFour
                | LinePattern::OpenFour
                | LinePattern::DoubleFourInLine
                | LinePattern::Five
        ) {
            threatening_axes += 1;
        }
        axes.push(AxisAnatomy {
            direction: dir,
            left_contiguous: left_c,
            right_contiguous: right_c,
            left_jump_stones: left_j,
            right_jump_stones: right_j,
            total_contiguous_if_placed: total_contig,
            available_span_before_block: total_span,
            pattern: pat,
        });
    }

    SquareGeometryInspection {
        coord,
        algebraic: coord.to_algebraic(n),
        color,
        axes,
        longest_run_if_placed: longest_run,
        active_dead_axes,
        fork_candidate: threatening_axes >= 2,
    }
}

fn scan_ray(
    board: &Board,
    origin: Coord,
    dr: i16,
    dc: i16,
    color: Color,
    n: u8,
) -> (u8, u8, u8) {
    let mut contig = 0u8;
    let mut in_contig = true;
    let mut jump = 0u8;
    let mut seen_single_gap = false;
    let mut span = 0u8;

    for step in 1i16..=5i16 {
        let Some(pos) = origin.step(dr, dc, step, n) else {
            break;
        };
        match board.get(pos) {
            Cell::Stone(c) if c == color => {
                span += 1;
                if in_contig {
                    contig += 1;
                } else {
                    jump += 1;
                }
            }
            Cell::Empty => {
                span += 1;
                if in_contig {
                    in_contig = false;
                    seen_single_gap = true;
                } else if seen_single_gap {
                    seen_single_gap = false;
                }
            }
            Cell::Stone(_) => {
                // Blocked by opponent stone.
                break;
            }
        }
    }
    (contig, jump, span)
}

/// Finds all empty intersections on `board` forming a structural fork (`>= 2` threatening axes)
/// for `color`.
pub fn find_fork_intersections(board: &Board, color: Color) -> Vec<SquareGeometryInspection> {
    let n = board.size();
    let mut out = Vec::new();
    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if board.get(coord) != Cell::Empty {
                continue;
            }
            let insp = inspect_square_geometry(board, coord, color);
            if insp.fork_candidate {
                out.push(insp);
            }
        }
    }
    out
}
