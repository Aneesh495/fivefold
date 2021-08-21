use serde::{Deserialize, Serialize};

use fivefold_core_types::*;

mod fivefold_core_types {
    pub use crate::board::Board;
    pub use crate::coord::{Cell, Color, Coord, Direction};
    pub use crate::profile::WinRule;
}

/// A contiguous 5-cell winning window on an N x N board.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FiveWindow {
    pub id: usize,
    pub direction: Direction,
    pub coords: [Coord; 5],
}

/// Dead/live window classification for a specific board state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardWindowStats {
    pub total_five_windows: usize,
    pub black_live_windows: usize,
    pub white_live_windows: usize,
    pub dead_windows: usize,
    pub empty_windows: usize,
    pub black_max_fill: u8,
    pub white_max_fill: u8,
}

/// Precomputed geometric index of all 5-cell windows on a square N x N board.
#[derive(Debug, Clone)]
pub struct BoardGeometry {
    pub board_size: u8,
    pub windows: Vec<FiveWindow>,
    /// For each cell `r * N + c`, the list of `FiveWindow` IDs containing that cell.
    pub cell_to_windows: Vec<Vec<usize>>,
}

impl BoardGeometry {
    /// Builds the complete 5-window geometry table for `board_size` (5..=19).
    pub fn for_size(board_size: u8) -> Self {
        let n = board_size as usize;
        let mut windows = Vec::new();
        let mut cell_to_windows = vec![Vec::new(); n * n];

        for r in 0..board_size {
            for c in 0..board_size {
                let start = Coord::new(r, c);
                for dir in Direction::ALL {
                    let (dr, dc) = dir.delta();
                    let mut coords = [start; 5];
                    let mut valid = true;
                    for step in 0..5i16 {
                        if let Some(pt) = start.step(dr, dc, step, board_size) {
                            coords[step as usize] = pt;
                        } else {
                            valid = false;
                            break;
                        }
                    }
                    if valid {
                        let id = windows.len();
                        for &pt in &coords {
                            cell_to_windows[pt.to_index(board_size)].push(id);
                        }
                        windows.push(FiveWindow {
                            id,
                            direction: dir,
                            coords,
                        });
                    }
                }
            }
        }

        Self {
            board_size,
            windows,
            cell_to_windows,
        }
    }

    /// Returns all `FiveWindow`s passing through `coord`.
    pub fn windows_at(&self, coord: Coord) -> impl Iterator<Item = &FiveWindow> {
        let idx = coord.to_index(self.board_size);
        self.cell_to_windows[idx]
            .iter()
            .map(|&wid| &self.windows[wid])
    }

    /// Computes live vs dead 5-window statistics on `board`.
    ///
    /// A window is dead when it contains stones of BOTH colors (so neither side can complete
    /// a contiguous 5 within that window). Under `ExactlyFive`, a window is also unavailable
    /// for a player if completing it would fuse with an adjacent friendly stone into 6+.
    pub fn analyze_windows(
        &self,
        board: &Board,
        win_rule_black: WinRule,
        win_rule_white: WinRule,
    ) -> BoardWindowStats {
        let mut black_live = 0usize;
        let mut white_live = 0usize;
        let mut dead = 0usize;
        let mut empty = 0usize;
        let mut black_max_fill = 0u8;
        let mut white_max_fill = 0u8;

        for w in &self.windows {
            let mut b = 0u8;
            let mut wh = 0u8;
            for &pt in &w.coords {
                match board.get(pt) {
                    Cell::Stone(Color::Black) => b += 1,
                    Cell::Stone(Color::White) => wh += 1,
                    Cell::Empty => {}
                }
            }
            if b == 0 && wh == 0 {
                empty += 1;
                black_live += 1;
                white_live += 1;
            } else if b > 0 && wh > 0 {
                dead += 1;
            } else if b > 0 {
                let blocked_by_overline =
                    win_rule_black == WinRule::ExactlyFive && self.window_has_overline_guard(board, w, Color::Black);
                if blocked_by_overline {
                    dead += 1;
                } else {
                    black_live += 1;
                    if b > black_max_fill {
                        black_max_fill = b;
                    }
                }
            } else {
                let blocked_by_overline =
                    win_rule_white == WinRule::ExactlyFive && self.window_has_overline_guard(board, w, Color::White);
                if blocked_by_overline {
                    dead += 1;
                } else {
                    white_live += 1;
                    if wh > white_max_fill {
                        white_max_fill = wh;
                    }
                }
            }
        }

        BoardWindowStats {
            total_five_windows: self.windows.len(),
            black_live_windows: black_live,
            white_live_windows: white_live,
            dead_windows: dead,
            empty_windows: empty,
            black_max_fill,
            white_max_fill,
        }
    }

    fn window_has_overline_guard(&self, board: &Board, w: &FiveWindow, color: Color) -> bool {
        let (dr, dc) = w.direction.delta();
        let before = w.coords[0].step(-dr, -dc, 1, self.board_size);
        let after = w.coords[4].step(dr, dc, 1, self.board_size);
        before.is_some_and(|p| board.get(p) == Cell::Stone(color))
            || after.is_some_and(|p| board.get(p) == Cell::Stone(color))
    }

    /// Computes per-cell live-window centrality potential for `color` at `coord`.
    pub fn live_window_degree(&self, board: &Board, coord: Coord, color: Color) -> usize {
        if board.get(coord) != Cell::Empty {
            return 0;
        }
        let opp = color.opponent();
        self.windows_at(coord)
            .filter(|w| !w.coords.iter().any(|&p| board.get(p) == Cell::Stone(opp)))
            .count()
    }
}
