use crate::board::{Board, MAX_BOARD_SIZE};
use crate::coord::{Cell, Color, Coord, Seat};
use crate::opening::{GameState, OpeningPhase};
use crate::profile::RuleProfileId;

/// Deterministic 128-bit split Zobrist hash `(hi, lo)` to prevent search/DAG collisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ZobristKey {
    pub hi: u64,
    pub lo: u64,
}

impl ZobristKey {
    pub const ZERO: Self = Self { hi: 0, lo: 0 };

    #[inline]
    pub const fn xor(self, other: Self) -> Self {
        Self {
            hi: self.hi ^ other.hi,
            lo: self.lo ^ other.lo,
        }
    }

    pub fn to_hex(self) -> String {
        format!("{:016x}{:016x}", self.hi, self.lo)
    }
}

#[inline]
const fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e3779b97f4a7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

#[inline]
const fn key_from_seed(seed: u64) -> ZobristKey {
    let lo = splitmix64(seed);
    let hi = splitmix64(seed ^ 0xd6e8feb86659fd93);
    ZobristKey { hi, lo }
}

const MAX_CELLS: usize = MAX_BOARD_SIZE * MAX_BOARD_SIZE;

/// Precomputed deterministic Zobrist table.
pub struct ZobristTable {
    stones: [[ZobristKey; MAX_CELLS]; 2],
    turn_black: ZobristKey,
    turn_white: ZobristKey,
    turn_none: ZobristKey,
    swap_flipped: ZobristKey,
}

impl ZobristTable {
    pub const fn new() -> Self {
        let mut stones = [[ZobristKey::ZERO; MAX_CELLS]; 2];
        let mut idx = 0usize;
        while idx < MAX_CELLS {
            stones[0][idx] = key_from_seed(0x1000_0000 + (idx as u64) * 2);
            stones[1][idx] = key_from_seed(0x1000_0000 + (idx as u64) * 2 + 1);
            idx += 1;
        }
        Self {
            stones,
            turn_black: key_from_seed(0x2000_0001),
            turn_white: key_from_seed(0x2000_0002),
            turn_none: key_from_seed(0x2000_0003),
            swap_flipped: key_from_seed(0x3000_0001),
        }
    }

    #[inline]
    pub fn stone_key(&self, coord: Coord, board_size: u8, color: Color) -> ZobristKey {
        self.stones[color.index()][coord.to_index(board_size)]
    }

    #[inline]
    pub fn turn_flip_key(&self) -> ZobristKey {
        self.turn_black.xor(self.turn_white)
    }

    /// Computes a full 128-bit Zobrist hash for `board` + `to_move` + `profile`.
    pub fn hash_board(&self, board: &Board, to_move: Option<Color>, profile_id: RuleProfileId) -> ZobristKey {
        let n = board.size();
        let mut h = key_from_seed(0x4000_0000 + (profile_id as u64) * 97 + u64::from(n));
        for r in 0..n {
            for c in 0..n {
                let coord = Coord::new(r, c);
                if let Cell::Stone(color) = board.get(coord) {
                    h = h.xor(self.stone_key(coord, n, color));
                }
            }
        }
        match to_move {
            Some(Color::Black) => h = h.xor(self.turn_black),
            Some(Color::White) => h = h.xor(self.turn_white),
            None => h = h.xor(self.turn_none),
        }
        h
    }

    /// Computes a full 128-bit Zobrist hash for an entire `GameState` including opening phase
    /// and seat mapping.
    pub fn hash_state(&self, state: &GameState) -> ZobristKey {
        let mut h = self.hash_board(&state.board, state.to_move_color, state.profile.id);
        let phase_tag: u64 = match &state.phase {
            OpeningPhase::Swap2Place1 => 1,
            OpeningPhase::Swap2Place2 => 2,
            OpeningPhase::Swap2Place3 => 3,
            OpeningPhase::Swap2FirstChoice => 4,
            OpeningPhase::Swap2Place4 => 5,
            OpeningPhase::Swap2Place5 => 6,
            OpeningPhase::Swap2SecondChoice => 7,
            OpeningPhase::SoosyrvMove1Center => 8,
            OpeningPhase::SoosyrvMove2 => 9,
            OpeningPhase::SoosyrvMove3 => 10,
            OpeningPhase::SoosyrvSwap1 => 11,
            OpeningPhase::SoosyrvMove4 => 12,
            OpeningPhase::SoosyrvSwap2 => 13,
            OpeningPhase::SoosyrvPropose5 => 14,
            OpeningPhase::SoosyrvChoose5 => 15,
            OpeningPhase::NormalPlay => 16,
            OpeningPhase::Finished(_) => 17,
        };
        h = h.xor(key_from_seed(0x5000_0000 + phase_tag));
        if state.black_seat == Seat::PlayerTwo {
            h = h.xor(self.swap_flipped);
        }
        for (i, &cand) in state.proposed_fifth_moves.iter().enumerate() {
            h = h.xor(key_from_seed(
                0x6000_0000 + (i as u64) * 512 + (cand.to_index(state.profile.board_size) as u64),
            ));
        }
        h
    }
}

pub static ZOBRIST: ZobristTable = ZobristTable::new();
