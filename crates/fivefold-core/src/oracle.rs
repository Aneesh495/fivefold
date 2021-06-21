use crate::board::Board;
use crate::coord::{Cell, Color, Coord, Direction};
use crate::profile::{RuleProfile, WinRule};
use crate::renju::FoulKind;

/// Completely independent slow reference oracle that inspects raw board cells without using
/// bitmasks, `LineWindow`, or incremental caches.
///
/// Used to cross-check incremental board logic, Renju forbidden rules, and proof verification.
pub struct SlowBoardOracle;

impl SlowBoardOracle {
    /// Reads the cell array directly without touching bitmasks.
    #[inline]
    fn cell_at(cells: &[Cell], size: u8, r: i16, c: i16) -> Option<Cell> {
        let limit = i16::from(size);
        if r < 0 || c < 0 || r >= limit || c >= limit {
            return None;
        }
        Some(cells[(r as usize) * (size as usize) + (c as usize)])
    }

    /// Counts contiguous stones of `color` passing through `(r, c)` along `(dr, dc)`
    /// assuming `(r, c)` currently holds (or would hold) `color`.
    pub fn contiguous_run(
        cells: &[Cell],
        size: u8,
        coord: Coord,
        dir: Direction,
        color: Color,
    ) -> u8 {
        let (dr, dc) = dir.delta();
        let mut count = 1u8;
        let mut step = 1i16;
        while let Some(Cell::Stone(c)) = Self::cell_at(
            cells,
            size,
            i16::from(coord.row) + dr * step,
            i16::from(coord.col) + dc * step,
        ) {
            if c == color {
                count += 1;
                step += 1;
            } else {
                break;
            }
        }
        let mut step = 1i16;
        while let Some(Cell::Stone(c)) = Self::cell_at(
            cells,
            size,
            i16::from(coord.row) - dr * step,
            i16::from(coord.col) - dc * step,
        ) {
            if c == color {
                count += 1;
                step += 1;
            } else {
                break;
            }
        }
        count
    }

    /// Independent win check if `color` is placed at `coord`.
    pub fn is_win_if_placed(
        cells: &[Cell],
        size: u8,
        coord: Coord,
        color: Color,
        win_rule: WinRule,
    ) -> bool {
        let idx = coord.to_index(size);
        if cells[idx] != Cell::Empty {
            return false;
        }
        let mut scratch = cells.to_vec();
        scratch[idx] = Cell::Stone(color);
        for dir in Direction::ALL {
            let run = Self::contiguous_run(&scratch, size, coord, dir, color);
            let wins = match win_rule {
                WinRule::FiveOrMore => run >= 5,
                WinRule::ExactlyFive => run == 5,
            };
            if wins {
                return true;
            }
        }
        false
    }

    /// Independent check whether `coord` is a straight four for Black along `dir` in `cells`.
    fn is_straight_four_along_dir(
        cells: &[Cell],
        size: u8,
        coord: Coord,
        dir: Direction,
    ) -> bool {
        let (dr, dc) = dir.delta();
        let r0 = i16::from(coord.row);
        let c0 = i16::from(coord.col);
        if Self::cell_at(cells, size, r0, c0) != Some(Cell::Stone(Color::Black)) {
            return false;
        }
        let mut neg = 0i16;
        while Self::cell_at(cells, size, r0 - dr * (neg + 1), c0 - dc * (neg + 1))
            == Some(Cell::Stone(Color::Black))
        {
            neg += 1;
        }
        let mut pos = 0i16;
        while Self::cell_at(cells, size, r0 + dr * (pos + 1), c0 + dc * (pos + 1))
            == Some(Cell::Stone(Color::Black))
        {
            pos += 1;
        }
        if neg + 1 + pos != 4 {
            return false;
        }
        let left_end = Self::cell_at(cells, size, r0 - dr * (neg + 1), c0 - dc * (neg + 1));
        let right_end = Self::cell_at(cells, size, r0 + dr * (pos + 1), c0 + dc * (pos + 1));
        if left_end != Some(Cell::Empty) || right_end != Some(Cell::Empty) {
            return false;
        }
        let left_outer = Self::cell_at(cells, size, r0 - dr * (neg + 2), c0 - dc * (neg + 2));
        let right_outer = Self::cell_at(cells, size, r0 + dr * (pos + 2), c0 + dc * (pos + 2));
        left_outer != Some(Cell::Stone(Color::Black))
            && right_outer != Some(Cell::Stone(Color::Black))
    }

    /// Independent slow RIF Renju foul check on raw cell slice.
    pub fn black_foul_slow(cells: &[Cell], size: u8, coord: Coord) -> Option<FoulKind> {
        Self::black_foul_recursive(&mut cells.to_vec(), size, coord, 0)
    }

    fn black_foul_recursive(
        cells: &mut Vec<Cell>,
        size: u8,
        coord: Coord,
        depth: usize,
    ) -> Option<FoulKind> {
        let idx = coord.to_index(size);
        if cells[idx] != Cell::Empty || depth >= 64 {
            return None;
        }
        cells[idx] = Cell::Stone(Color::Black);

        // 1. Exact-5 win precedence.
        for dir in Direction::ALL {
            if Self::contiguous_run(cells, size, coord, dir, Color::Black) == 5 {
                cells[idx] = Cell::Empty;
                return None;
            }
        }

        // 2. Overline check.
        for dir in Direction::ALL {
            if Self::contiguous_run(cells, size, coord, dir, Color::Black) >= 6 {
                cells[idx] = Cell::Empty;
                return Some(FoulKind::Overline);
            }
        }

        // 3. Fours count across all 4 directions.
        let mut total_fours = 0usize;
        let mut axis_has_four = [false; 4];
        for (dir_idx, dir) in Direction::ALL.iter().copied().enumerate() {
            let (dr, dc) = dir.delta();
            let mut five_makers = Vec::new();
            for step in -4i16..=4i16 {
                if step == 0 {
                    continue;
                }
                if let Some(Cell::Empty) = Self::cell_at(
                    cells,
                    size,
                    i16::from(coord.row) + dr * step,
                    i16::from(coord.col) + dc * step,
                ) {
                    let q = Coord::new(
                        (i16::from(coord.row) + dr * step) as u8,
                        (i16::from(coord.col) + dc * step) as u8,
                    );
                    let q_idx = q.to_index(size);
                    cells[q_idx] = Cell::Stone(Color::Black);
                    let run = Self::contiguous_run(cells, size, q, dir, Color::Black);
                    cells[q_idx] = Cell::Empty;
                    if run == 5 {
                        five_makers.push(step);
                    }
                }
            }
            if five_makers.len() >= 2 {
                axis_has_four[dir_idx] = true;
                if five_makers.len() == 2 && Self::is_straight_four_along_dir(cells, size, coord, dir) {
                    total_fours += 1;
                } else {
                    total_fours += 2;
                }
            } else if five_makers.len() == 1 {
                axis_has_four[dir_idx] = true;
                total_fours += 1;
            }
        }
        if total_fours >= 2 {
            cells[idx] = Cell::Empty;
            return Some(FoulKind::DoubleFour);
        }

        // 4. Recursive double-three check.
        let mut real_threes = 0usize;
        for (dir_idx, dir) in Direction::ALL.iter().copied().enumerate() {
            if axis_has_four[dir_idx] {
                continue;
            }
            let (dr, dc) = dir.delta();
            let mut axis_has_real_three = false;
            for step in -3i16..=3i16 {
                if step == 0 {
                    continue;
                }
                if let Some(Cell::Empty) = Self::cell_at(
                    cells,
                    size,
                    i16::from(coord.row) + dr * step,
                    i16::from(coord.col) + dc * step,
                ) {
                    let q = Coord::new(
                        (i16::from(coord.row) + dr * step) as u8,
                        (i16::from(coord.col) + dc * step) as u8,
                    );
                    let q_idx = q.to_index(size);
                    cells[q_idx] = Cell::Stone(Color::Black);
                    let makes_sf = Self::is_straight_four_along_dir(cells, size, coord, dir)
                        && Self::is_straight_four_along_dir(cells, size, q, dir);
                    cells[q_idx] = Cell::Empty;
                    if makes_sf && Self::black_foul_recursive(cells, size, q, depth + 1).is_none() {
                        axis_has_real_three = true;
                        break;
                    }
                }
            }
            if axis_has_real_three {
                real_threes += 1;
            }
        }

        cells[idx] = Cell::Empty;
        if real_threes >= 2 {
            Some(FoulKind::DoubleThree)
        } else {
            None
        }
    }

    /// Independent legal-move check for normal play on `board` under `profile`.
    pub fn is_legal_normal_move(board: &Board, profile: &RuleProfile, color: Color, coord: Coord) -> bool {
        if coord.row >= board.size() || coord.col >= board.size() {
            return false;
        }
        let cells = board.cells();
        if cells[coord.to_index(board.size())] != Cell::Empty {
            return false;
        }
        if profile.has_forbidden_moves(color) && color == Color::Black {
            return Self::black_foul_slow(cells, board.size(), coord).is_none();
        }
        true
    }
}
