use serde::{Deserialize, Serialize};

use crate::coord::{Cell, Color, Coord, Direction};
use crate::error::CoreError;
use crate::patterns::{CellPatternSummary, LineClassification, LineWindow};
use crate::profile::{RuleProfile, WinRule};

/// Maximum supported board side length.
pub const MAX_BOARD_SIZE: usize = 19;
/// Maximum number of diagonals per diagonal family (2 * 19 - 1 = 37).
pub const MAX_DIAGS: usize = 2 * MAX_BOARD_SIZE - 1;

/// Structured tactical and neighborhood move masks over an N x N board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveMasks {
    pub board_size: u8,
    pub occupied: Vec<Coord>,
    pub neighborhood_r1: Vec<Coord>,
    pub neighborhood_r2: Vec<Coord>,
    pub black_fives: Vec<Coord>,
    pub white_fives: Vec<Coord>,
    pub black_fours: Vec<Coord>,
    pub white_fours: Vec<Coord>,
    pub black_open_threes: Vec<Coord>,
    pub white_open_threes: Vec<Coord>,
    pub black_overlines: Vec<Coord>,
}

/// High-speed board with directional bitmasks and incremental line-pattern caches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    size: u8,
    cells: Vec<Cell>,
    stone_count: usize,
    // Directional bitmasks for O(1) 13-cell window extraction.
    rows: [[u32; MAX_BOARD_SIZE]; 2],
    cols: [[u32; MAX_BOARD_SIZE]; 2],
    diag_down: [[u32; MAX_DIAGS]; 2],
    diag_up: [[u32; MAX_DIAGS]; 2],
    // Incremental per-cell pattern cache for [Black, White], stored under the board's win rules.
    win_rule_black: WinRule,
    win_rule_white: WinRule,
    cache_black: Vec<CellPatternSummary>,
    cache_white: Vec<CellPatternSummary>,
}

impl Board {
    /// Creates an empty `size x size` board configured with profile win rules.
    pub fn new(size: u8, win_rule_black: WinRule, win_rule_white: WinRule) -> Result<Self, CoreError> {
        if !(5..=19).contains(&size) {
            return Err(CoreError::InvalidBoardSize(size));
        }
        let total = (size as usize) * (size as usize);
        let mut cache_black = Vec::with_capacity(total);
        let mut cache_white = Vec::with_capacity(total);
        for idx in 0..total {
            let c = Coord::from_index(idx, size);
            cache_black.push(CellPatternSummary::empty(c, Color::Black));
            cache_white.push(CellPatternSummary::empty(c, Color::White));
        }
        let mut board = Self {
            size,
            cells: vec![Cell::Empty; total],
            stone_count: 0,
            rows: [[0; MAX_BOARD_SIZE]; 2],
            cols: [[0; MAX_BOARD_SIZE]; 2],
            diag_down: [[0; MAX_DIAGS]; 2],
            diag_up: [[0; MAX_DIAGS]; 2],
            win_rule_black,
            win_rule_white,
            cache_black,
            cache_white,
        };
        board.recompute_all_caches();
        Ok(board)
    }

    /// Creates an empty board matching a `RuleProfile`.
    pub fn for_profile(profile: &RuleProfile) -> Result<Self, CoreError> {
        profile.validate()?;
        Self::new(
            profile.board_size,
            profile.win_rule_black,
            profile.win_rule_white,
        )
    }

    #[inline]
    pub const fn size(&self) -> u8 {
        self.size
    }

    #[inline]
    pub const fn stone_count(&self) -> usize {
        self.stone_count
    }

    #[inline]
    pub fn is_full(&self) -> bool {
        self.stone_count == self.cells.len()
    }

    #[inline]
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    #[inline]
    pub fn get(&self, coord: Coord) -> Cell {
        self.cells[coord.to_index(self.size)]
    }

    #[inline]
    pub fn win_rule_for(&self, color: Color) -> WinRule {
        match color {
            Color::Black => self.win_rule_black,
            Color::White => self.win_rule_white,
        }
    }

    /// Maps `(coord, dir)` to `(line_idx, pos_in_line, line_len)`.
    #[inline]
    pub fn line_coordinates(&self, coord: Coord, dir: Direction) -> (usize, usize, usize) {
        let n = self.size as usize;
        let r = coord.row as usize;
        let c = coord.col as usize;
        match dir {
            Direction::Horizontal => (r, c, n),
            Direction::Vertical => (c, r, n),
            Direction::DiagDownRight => {
                let idx = r + (n - 1) - c;
                let pos = r.min(c);
                let len = n - r.abs_diff(c);
                (idx, pos, len)
            }
            Direction::DiagUpRight => {
                let sum = r + c;
                let pos = if sum < n { c } else { (n - 1) - r };
                let len = if sum < n { sum + 1 } else { 2 * n - 1 - sum };
                (sum, pos, len)
            }
        }
    }

    /// Returns the bitmasks `(black_line, white_line, pos_in_line, line_len)` for `(coord, dir)`.
    #[inline]
    fn line_bitmasks(&self, coord: Coord, dir: Direction) -> (u32, u32, usize, usize) {
        let (idx, pos, len) = self.line_coordinates(coord, dir);
        let (b, w) = match dir {
            Direction::Horizontal => (self.rows[0][idx], self.rows[1][idx]),
            Direction::Vertical => (self.cols[0][idx], self.cols[1][idx]),
            Direction::DiagDownRight => (self.diag_down[0][idx], self.diag_down[1][idx]),
            Direction::DiagUpRight => (self.diag_up[0][idx], self.diag_up[1][idx]),
        };
        (b, w, pos, len)
    }

    /// Extracts the 13-cell `LineWindow` around `coord` along `dir` for `color` in O(1) bit ops.
    #[inline]
    pub fn line_window(&self, coord: Coord, dir: Direction, color: Color) -> LineWindow {
        let (b, w, pos, len) = self.line_bitmasks(coord, dir);
        let (friendly_bits, opp_bits) = match color {
            Color::Black => (b, w),
            Color::White => (w, b),
        };
        // Project all three aligned bitfields together rather than scanning
        // 13 positions. The projected valid span supplies the border mask.
        const WINDOW_MASK: u32 = (1 << LineWindow::LEN) - 1;
        let project = |bits: u32| -> u16 {
            let shifted = if pos >= LineWindow::CENTER {
                bits >> (pos - LineWindow::CENTER)
            } else {
                bits << (LineWindow::CENTER - pos)
            };
            (shifted & WINDOW_MASK) as u16
        };
        let valid = project((1u32 << len) - 1);
        let friendly = project(friendly_bits) & valid;
        let blocked = (project(opp_bits) & valid & !friendly)
            | ((WINDOW_MASK as u16) & !valid);
        LineWindow { friendly, blocked }
    }

    /// Places a stone without rule checks (used internally or by opening/search layers).
    pub fn place_stone(&mut self, coord: Coord, color: Color) -> Result<(), CoreError> {
        let idx = coord.to_index(self.size);
        if let Cell::Stone(existing) = self.cells[idx] {
            return Err(CoreError::OccupiedSquare {
                coord,
                occupant: existing,
            });
        }
        self.cells[idx] = Cell::Stone(color);
        self.stone_count += 1;
        self.toggle_bitmasks(coord, color, true);
        self.update_incremental_caches_around(coord);
        Ok(())
    }

    /// Removes a stone at `coord`, restoring empty state and updating incremental caches.
    pub fn remove_stone(&mut self, coord: Coord) -> Result<Color, CoreError> {
        let idx = coord.to_index(self.size);
        let color = match self.cells[idx] {
            Cell::Empty => {
                return Err(CoreError::InconsistentPosition(format!(
                    "cannot remove stone from empty square {coord}"
                )))
            }
            Cell::Stone(c) => c,
        };
        self.cells[idx] = Cell::Empty;
        self.stone_count -= 1;
        self.toggle_bitmasks(coord, color, false);
        self.update_incremental_caches_around(coord);
        Ok(color)
    }

    fn toggle_bitmasks(&mut self, coord: Coord, color: Color, set: bool) {
        let ci = color.index();
        for dir in Direction::ALL {
            let (line_idx, pos, _) = self.line_coordinates(coord, dir);
            let bit = 1u32 << pos;
            let target = match dir {
                Direction::Horizontal => &mut self.rows[ci][line_idx],
                Direction::Vertical => &mut self.cols[ci][line_idx],
                Direction::DiagDownRight => &mut self.diag_down[ci][line_idx],
                Direction::DiagUpRight => &mut self.diag_up[ci][line_idx],
            };
            if set {
                *target |= bit;
            } else {
                *target &= !bit;
            }
        }
    }

    fn recompute_cell_cache(&mut self, coord: Coord) {
        let idx = coord.to_index(self.size);
        if !self.cells[idx].is_empty() {
            self.cache_black[idx] = CellPatternSummary::empty(coord, Color::Black);
            self.cache_white[idx] = CellPatternSummary::empty(coord, Color::White);
            return;
        }
        let mut axes_b: [LineClassification; 4] = std::array::from_fn(|i| {
            let dir = Direction::ALL[i];
            self.line_window(coord, dir, Color::Black)
                .classify_if_placed(self.win_rule_black)
        });
        let _ = &mut axes_b;
        self.cache_black[idx] = CellPatternSummary::from_axes(coord, Color::Black, &axes_b);

        let axes_w: [LineClassification; 4] = std::array::from_fn(|i| {
            let dir = Direction::ALL[i];
            self.line_window(coord, dir, Color::White)
                .classify_if_placed(self.win_rule_white)
        });
        self.cache_white[idx] = CellPatternSummary::from_axes(coord, Color::White, &axes_w);
    }

    fn recompute_all_caches(&mut self) {
        let n = self.size;
        for r in 0..n {
            for c in 0..n {
                self.recompute_cell_cache(Coord::new(r, c));
            }
        }
    }

    fn update_incremental_caches_around(&mut self, center: Coord) {
        self.recompute_cell_cache(center);
        for dir in Direction::ALL {
            let (dr, dc) = dir.delta();
            for step in -6i16..=6i16 {
                if step == 0 {
                    continue;
                }
                if let Some(c) = center.step(dr, dc, step, self.size) {
                    self.recompute_cell_cache(c);
                }
            }
        }
    }

    /// Returns cached pattern summary at `coord` for `color`.
    #[inline]
    pub fn cell_summary(&self, coord: Coord, color: Color) -> &CellPatternSummary {
        let idx = coord.to_index(self.size);
        match color {
            Color::Black => &self.cache_black[idx],
            Color::White => &self.cache_white[idx],
        }
    }

    /// Evaluates pattern classifications along all 4 axes if `color` were placed at `coord`.
    pub fn classify_candidate(&self, coord: Coord, color: Color) -> [LineClassification; 4] {
        let rule = self.win_rule_for(color);
        std::array::from_fn(|i| {
            let dir = Direction::ALL[i];
            self.line_window(coord, dir, color).classify_if_placed(rule)
        })
    }

    /// Checks whether the stone just placed at `coord` of `color` forms a winning line.
    pub fn is_winning_move(&self, coord: Coord, color: Color) -> bool {
        if self.get(coord) != Cell::Stone(color) {
            return false;
        }
        let rule = self.win_rule_for(color);
        for dir in Direction::ALL {
            let w = self.line_window(coord, dir, color);
            let run = w.contiguous_run_at(LineWindow::CENTER);
            let wins = match rule {
                WinRule::FiveOrMore => run >= 5,
                WinRule::ExactlyFive => run == 5,
            };
            if wins {
                return true;
            }
        }
        false
    }

    /// Scans the entire board to check if `color` currently has any winning line.
    pub fn has_winning_line(&self, color: Color) -> Option<Vec<Coord>> {
        let n = self.size;
        let rule = self.win_rule_for(color);
        for r in 0..n {
            for c in 0..n {
                let start = Coord::new(r, c);
                if self.get(start) != Cell::Stone(color) {
                    continue;
                }
                for dir in Direction::ALL {
                    let (dr, dc) = dir.delta();
                    // Only start from the beginning of a contiguous run along this direction.
                    if let Some(prev) = start.step(-dr, -dc, 1, n) {
                        if self.get(prev) == Cell::Stone(color) {
                            continue;
                        }
                    }
                    let mut line = vec![start];
                    let mut cur = start;
                    while let Some(next) = cur.step(dr, dc, 1, n) {
                        if self.get(next) == Cell::Stone(color) {
                            line.push(next);
                            cur = next;
                        } else {
                            break;
                        }
                    }
                    let wins = match rule {
                        WinRule::FiveOrMore => line.len() >= 5,
                        WinRule::ExactlyFive => line.len() == 5,
                    };
                    if wins {
                        return Some(line);
                    }
                }
            }
        }
        None
    }

    /// Computes structured candidate and threat masks from incremental caches.
    pub fn compute_move_masks(&self) -> MoveMasks {
        let n = self.size;
        let total = (n as usize) * (n as usize);
        let mut occupied = Vec::with_capacity(self.stone_count);
        let mut r1_flags = vec![false; total];
        let mut r2_flags = vec![false; total];
        let mut black_fives = Vec::new();
        let mut white_fives = Vec::new();
        let mut black_fours = Vec::new();
        let mut white_fours = Vec::new();
        let mut black_open_threes = Vec::new();
        let mut white_open_threes = Vec::new();
        let mut black_overlines = Vec::new();

        for r in 0..n {
            for c in 0..n {
                let coord = Coord::new(r, c);
                let idx = coord.to_index(n);
                if !self.cells[idx].is_empty() {
                    occupied.push(coord);
                    for dr in -2i16..=2i16 {
                        for dc in -2i16..=2i16 {
                            if let Some(nb) = Coord::checked(i16::from(r) + dr, i16::from(c) + dc, n).ok() {
                                let nb_idx = nb.to_index(n);
                                if self.cells[nb_idx].is_empty() {
                                    r2_flags[nb_idx] = true;
                                    if dr.abs() <= 1 && dc.abs() <= 1 {
                                        r1_flags[nb_idx] = true;
                                    }
                                }
                            }
                        }
                    }
                } else {
                    let sb = &self.cache_black[idx];
                    if sb.fives > 0 {
                        black_fives.push(coord);
                    }
                    if sb.overlines > 0 {
                        black_overlines.push(coord);
                    }
                    if sb.total_fours > 0 {
                        black_fours.push(coord);
                    }
                    if sb.open_threes > 0 {
                        black_open_threes.push(coord);
                    }

                    let sw = &self.cache_white[idx];
                    if sw.fives > 0 {
                        white_fives.push(coord);
                    }
                    if sw.total_fours > 0 {
                        white_fours.push(coord);
                    }
                    if sw.open_threes > 0 {
                        white_open_threes.push(coord);
                    }
                }
            }
        }

        let mut neighborhood_r1 = Vec::new();
        let mut neighborhood_r2 = Vec::new();
        for idx in 0..total {
            if r1_flags[idx] {
                neighborhood_r1.push(Coord::from_index(idx, n));
            }
            if r2_flags[idx] {
                neighborhood_r2.push(Coord::from_index(idx, n));
            }
        }

        MoveMasks {
            board_size: n,
            occupied,
            neighborhood_r1,
            neighborhood_r2,
            black_fives,
            white_fives,
            black_fours,
            white_fours,
            black_open_threes,
            white_open_threes,
            black_overlines,
        }
    }

    /// Counts stones per color `(black, white)`.
    pub fn stone_counts(&self) -> (usize, usize) {
        let mut b = 0usize;
        let mut w = 0usize;
        for cell in &self.cells {
            match cell {
                Cell::Stone(Color::Black) => b += 1,
                Cell::Stone(Color::White) => w += 1,
                Cell::Empty => {}
            }
        }
        (b, w)
    }

    /// Verifies that incremental caches and directional bitmasks match a full fresh recomputation.
    pub fn verify_incremental_consistency(&self) -> Result<(), CoreError> {
        let mut fresh = Board::new(self.size, self.win_rule_black, self.win_rule_white)?;
        for idx in 0..self.cells.len() {
            if let Cell::Stone(color) = self.cells[idx] {
                fresh.place_stone(Coord::from_index(idx, self.size), color)?;
            }
        }
        if fresh.rows != self.rows
            || fresh.cols != self.cols
            || fresh.diag_down != self.diag_down
            || fresh.diag_up != self.diag_up
        {
            return Err(CoreError::InconsistentPosition(
                "directional bitmasks diverged from cell array".to_string(),
            ));
        }
        if fresh.cache_black != self.cache_black || fresh.cache_white != self.cache_white {
            return Err(CoreError::InconsistentPosition(
                "incremental pattern cache diverged from full recomputation".to_string(),
            ));
        }
        Ok(())
    }

    /// Renders an ASCII diagram of the board with algebraic row/column labels.
    pub fn to_ascii(&self) -> String {
        let n = self.size;
        let mut out = String::new();
        out.push_str("   ");
        for c in 0..n {
            out.push(' ');
            out.push((b'A' + c) as char);
        }
        out.push('\n');
        for r in 0..n {
            let row_label = n - r;
            out.push_str(&format!("{row_label:>2} "));
            for c in 0..n {
                out.push(' ');
                out.push(self.get(Coord::new(r, c)).symbol());
            }
            out.push('\n');
        }
        out
    }
}
