use std::fmt;
use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// Stone color on the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Color {
    Black,
    White,
}

impl Color {
    /// Returns the opposite stone color.
    #[inline]
    pub const fn opponent(self) -> Self {
        match self {
            Self::Black => Self::White,
            Self::White => Self::Black,
        }
    }

    /// Single-character ASCII symbol for board dumps.
    #[inline]
    pub const fn symbol(self) -> char {
        match self {
            Self::Black => 'X',
            Self::White => 'O',
        }
    }

    /// Numeric index (0 for Black, 1 for White).
    #[inline]
    pub const fn index(self) -> usize {
        match self {
            Self::Black => 0,
            Self::White => 1,
        }
    }

    /// Human-readable label.
    #[inline]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Black => "Black",
            Self::White => "White",
        }
    }
}

/// Contents of a single board intersection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cell {
    Empty,
    Stone(Color),
}

impl Cell {
    #[inline]
    pub const fn is_empty(self) -> bool {
        matches!(self, Self::Empty)
    }

    #[inline]
    pub const fn color(self) -> Option<Color> {
        match self {
            Self::Empty => None,
            Self::Stone(c) => Some(c),
        }
    }

    #[inline]
    pub const fn symbol(self) -> char {
        match self {
            Self::Empty => '.',
            Self::Stone(c) => c.symbol(),
        }
    }
}

/// Player seat identity, distinct from stone color because Swap2/Soosyrv can swap colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Seat {
    PlayerOne,
    PlayerTwo,
}

impl Seat {
    #[inline]
    pub const fn other(self) -> Self {
        match self {
            Self::PlayerOne => Self::PlayerTwo,
            Self::PlayerTwo => Self::PlayerOne,
        }
    }

    #[inline]
    pub const fn label(self) -> &'static str {
        match self {
            Self::PlayerOne => "Seat 1",
            Self::PlayerTwo => "Seat 2",
        }
    }
}

/// 0-indexed board coordinate `(row, col)` where `(0, 0)` is top-left (A15 on 15x15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Coord {
    pub row: u8,
    pub col: u8,
}

impl Coord {
    #[inline]
    pub const fn new(row: u8, col: u8) -> Self {
        Self { row, col }
    }

    /// Checked creation verifying bounds against `board_size`.
    #[inline]
    pub fn checked(row: i16, col: i16, board_size: u8) -> Result<Self, CoreError> {
        let limit = i16::from(board_size);
        if row < 0 || col < 0 || row >= limit || col >= limit {
            return Err(CoreError::OutOfBounds {
                coord: (row, col),
                board_size,
            });
        }
        Ok(Self {
            row: row as u8,
            col: col as u8,
        })
    }

    /// Linear index into row-major arrays.
    #[inline]
    pub const fn to_index(self, board_size: u8) -> usize {
        (self.row as usize) * (board_size as usize) + (self.col as usize)
    }

    /// Reconstructs a coordinate from a row-major linear index.
    #[inline]
    pub const fn from_index(idx: usize, board_size: u8) -> Self {
        let s = board_size as usize;
        Self {
            row: (idx / s) as u8,
            col: (idx % s) as u8,
        }
    }

    /// Formats in standard Renju/Gomoku algebraic notation:
    /// columns `A..` left-to-right, rows `1..N` bottom-to-top (so center on 15x15 is `H8`).
    pub fn to_algebraic(self, board_size: u8) -> String {
        let col_char = (b'A' + self.col) as char;
        let row_num = board_size - self.row;
        format!("{col_char}{row_num}")
    }

    /// Parses algebraic coordinates like `h8`, `H8`, `a15`, `O1`.
    pub fn from_algebraic(input: &str, board_size: u8) -> Result<Self, CoreError> {
        let s = input.trim();
        if s.len() < 2 {
            return Err(CoreError::InvalidCoordString(input.to_string()));
        }
        let mut chars = s.chars();
        let first = chars
            .next()
            .ok_or_else(|| CoreError::InvalidCoordString(input.to_string()))?;
        let upper = first.to_ascii_uppercase();
        if !upper.is_ascii_alphabetic() {
            return Err(CoreError::InvalidCoordString(input.to_string()));
        }
        let col = (upper as u8) - b'A';
        if col >= board_size {
            return Err(CoreError::InvalidCoordString(input.to_string()));
        }
        let row_part: String = chars.collect();
        let row_num: u8 = row_part
            .parse()
            .map_err(|_| CoreError::InvalidCoordString(input.to_string()))?;
        if row_num == 0 || row_num > board_size {
            return Err(CoreError::InvalidCoordString(input.to_string()));
        }
        let row = board_size - row_num;
        Ok(Self { row, col })
    }

    /// Chebyshev distance (max of |dr|, |dc|).
    #[inline]
    pub fn chebyshev_dist(self, other: Self) -> u8 {
        let dr = self.row.abs_diff(other.row);
        let dc = self.col.abs_diff(other.col);
        dr.max(dc)
    }

    /// Manhattan distance.
    #[inline]
    pub fn manhattan_dist(self, other: Self) -> u8 {
        self.row.abs_diff(other.row) + self.col.abs_diff(other.col)
    }

    /// Steps by `(dr * step, dc * step)` within `board_size`.
    #[inline]
    pub fn step(self, dr: i16, dc: i16, step: i16, board_size: u8) -> Option<Self> {
        let nr = i32::from(self.row) + i32::from(dr) * i32::from(step);
        let nc = i32::from(self.col) + i32::from(dc) * i32::from(step);
        let limit = i32::from(board_size);
        if nr >= 0 && nc >= 0 && nr < limit && nc < limit {
            Some(Self {
                row: nr as u8,
                col: nc as u8,
            })
        } else {
            None
        }
    }
}

impl fmt::Display for Coord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({},{})", self.row, self.col)
    }
}

/// Four primary line axes on the Gomoku/Renju grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum Direction {
    Horizontal = 0,
    Vertical = 1,
    DiagDownRight = 2,
    DiagUpRight = 3,
}

impl Direction {
    pub const ALL: [Self; 4] = [
        Self::Horizontal,
        Self::Vertical,
        Self::DiagDownRight,
        Self::DiagUpRight,
    ];

    /// Unit `(dr, dc)` vector in positive axis order.
    #[inline]
    pub const fn delta(self) -> (i16, i16) {
        match self {
            Self::Horizontal => (0, 1),
            Self::Vertical => (1, 0),
            Self::DiagDownRight => (1, 1),
            Self::DiagUpRight => (-1, 1),
        }
    }

    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[inline]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Horizontal => "horizontal",
            Self::Vertical => "vertical",
            Self::DiagDownRight => "main-diagonal",
            Self::DiagUpRight => "anti-diagonal",
        }
    }
}

/// Dihedral group D4 symmetries of a square N x N board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Symmetry {
    Identity,
    Rot90,
    Rot180,
    Rot270,
    FlipH,
    FlipV,
    FlipDiagMain,
    FlipDiagAnti,
}

impl Symmetry {
    pub const ALL: [Self; 8] = [
        Self::Identity,
        Self::Rot90,
        Self::Rot180,
        Self::Rot270,
        Self::FlipH,
        Self::FlipV,
        Self::FlipDiagMain,
        Self::FlipDiagAnti,
    ];

    /// Applies the symmetry transform to `coord` on a board of side `n`.
    #[inline]
    pub const fn apply(self, coord: Coord, n: u8) -> Coord {
        let r = coord.row;
        let c = coord.col;
        let last = n - 1;
        match self {
            Self::Identity => Coord::new(r, c),
            Self::Rot90 => Coord::new(c, last - r),
            Self::Rot180 => Coord::new(last - r, last - c),
            Self::Rot270 => Coord::new(last - c, r),
            Self::FlipH => Coord::new(r, last - c),
            Self::FlipV => Coord::new(last - r, c),
            Self::FlipDiagMain => Coord::new(c, r),
            Self::FlipDiagAnti => Coord::new(last - c, last - r),
        }
    }

    /// Returns the inverse symmetry transform.
    #[inline]
    pub const fn inverse(self) -> Self {
        match self {
            Self::Identity => Self::Identity,
            Self::Rot90 => Self::Rot270,
            Self::Rot180 => Self::Rot180,
            Self::Rot270 => Self::Rot90,
            Self::FlipH => Self::FlipH,
            Self::FlipV => Self::FlipV,
            Self::FlipDiagMain => Self::FlipDiagMain,
            Self::FlipDiagAnti => Self::FlipDiagAnti,
        }
    }

    #[inline]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Identity => "identity",
            Self::Rot90 => "rot90",
            Self::Rot180 => "rot180",
            Self::Rot270 => "rot270",
            Self::FlipH => "flip_h",
            Self::FlipV => "flip_v",
            Self::FlipDiagMain => "flip_diag_main",
            Self::FlipDiagAnti => "flip_diag_anti",
        }
    }
}

#[cfg(test)]
mod displacement_tests {
    use super::Coord;

    #[test]
    fn signed_displacements_agree_with_wide_integer_coordinates() {
        let deltas = [i16::MIN, -256, -15, -1, 0, 1, 15, 256, i16::MAX];
        let steps = [i16::MIN, -256, -1, 0, 1, 256, i16::MAX];
        for start in [Coord::new(0, 0), Coord::new(7, 7), Coord::new(14, 14)] {
            for dr in deltas {
                for dc in deltas {
                    for step in steps {
                        let row = i64::from(start.row) + i64::from(dr) * i64::from(step);
                        let col = i64::from(start.col) + i64::from(dc) * i64::from(step);
                        let expected = if (0..15).contains(&row) && (0..15).contains(&col) {
                            Some(Coord::new(row as u8, col as u8))
                        } else {
                            None
                        };
                        assert_eq!(start.step(dr, dc, step, 15), expected);
                    }
                }
            }
        }
    }
}
