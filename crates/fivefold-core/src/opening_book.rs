use serde::{Deserialize, Serialize};

use crate::board::Board;
use crate::coord::{Cell, Color, Coord, Symmetry};
use crate::profile::RuleProfileId;

/// Curated theoretical opening line in Swap2 or RIF Renju.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpeningBookEntry {
    pub id: String,
    pub profile_id: RuleProfileId,
    pub name: String,
    pub moves: Vec<Coord>,
    pub expected_balance: String,
    pub notes: String,
}

/// Returns the built-in curated opening book for Swap2 and RIF Renju.
pub fn builtin_opening_book() -> Vec<OpeningBookEntry> {
    vec![
        OpeningBookEntry {
            id: "swap2-bal-01".to_string(),
            profile_id: RuleProfileId::StandardSwap2,
            name: "Standard Swap2 Diagonal-Knight Balance".to_string(),
            moves: vec![Coord::new(7, 7), Coord::new(6, 8), Coord::new(9, 6)],
            expected_balance: "Balanced (+/-80 cp); invites TakeWhite or PlaceTwoMore".to_string(),
            notes: "Classic Swap2 3-stone opening keeping center tension without giving Black an immediate 4-way fork.".to_string(),
        },
        OpeningBookEntry {
            id: "swap2-bal-02".to_string(),
            profile_id: RuleProfileId::StandardSwap2,
            name: "Standard Swap2 Orthogonal-Offset".to_string(),
            moves: vec![Coord::new(7, 7), Coord::new(7, 8), Coord::new(5, 6)],
            expected_balance: "Slightly sharp for Black; Seat 2 often extends +2 stones".to_string(),
            notes: "Offsets White's horizontal block with an upper-left knight jump.".to_string(),
        },
        OpeningBookEntry {
            id: "swap2-5stone-01".to_string(),
            profile_id: RuleProfileId::StandardSwap2,
            name: "Standard Swap2 5-Stone Counterweight".to_string(),
            moves: vec![
                Coord::new(7, 7),
                Coord::new(6, 7),
                Coord::new(8, 8),
                Coord::new(6, 8),
                Coord::new(9, 6),
            ],
            expected_balance: "Near-equal 5-stone position".to_string(),
            notes: "Seat 2 places White I9 and Black G6 to neutralize Black's initial diagonal.".to_string(),
        },
        OpeningBookEntry {
            id: "renju-kagetsu-book".to_string(),
            profile_id: RuleProfileId::RenjuRifSoosyrv8,
            name: "Soosyrv-8 Kagetsu (D4) Line".to_string(),
            moves: vec![Coord::new(7, 7), Coord::new(6, 7), Coord::new(6, 8), Coord::new(8, 8)],
            expected_balance: "Active tactical battle; requires balanced 5th-move proposals".to_string(),
            notes: "White's 4th move at I7 defends the lower-right diagonal against Black's Kagetsu triangle.".to_string(),
        },
        OpeningBookEntry {
            id: "renju-suigetsu-book".to_string(),
            profile_id: RuleProfileId::RenjuRifSoosyrv8,
            name: "Soosyrv-8 Suigetsu (D13) Counter".to_string(),
            moves: vec![Coord::new(7, 7), Coord::new(6, 7), Coord::new(9, 7), Coord::new(6, 8)],
            expected_balance: "Balanced positional opening".to_string(),
            notes: "Indirect 3rd-move spacing keeps 5th-move proposals rich in non-foul shapes.".to_string(),
        },
        OpeningBookEntry {
            id: "renju-kansei-book".to_string(),
            profile_id: RuleProfileId::RenjuRifSoosyrv8,
            name: "Soosyrv-8 Kansei (I1) Diagonal".to_string(),
            moves: vec![Coord::new(7, 7), Coord::new(6, 8), Coord::new(5, 9), Coord::new(8, 6)],
            expected_balance: "Balanced; White blocks anti-diagonal extension".to_string(),
            notes: "White's G7 block prevents an easy Black open three along the main anti-diagonal.".to_string(),
        },
        OpeningBookEntry {
            id: "freestyle-center-triangle".to_string(),
            profile_id: RuleProfileId::Freestyle15,
            name: "Freestyle Direct Center Triangle".to_string(),
            moves: vec![Coord::new(7, 7), Coord::new(7, 8), Coord::new(8, 6)],
            expected_balance: "Strong first-player initiative (freestyle)".to_string(),
            notes: "Demonstrates first-player initiative when Swap2 and Renju fouls are absent.".to_string(),
        },
    ]
}

/// Looks up any matching opening book entry modulo D4 symmetry on 15x15 boards.
pub fn lookup_opening_book(board: &Board) -> Option<(OpeningBookEntry, Symmetry)> {
    if board.size() != 15 || board.stone_count() < 3 || board.stone_count() > 6 {
        return None;
    }
    let book = builtin_opening_book();
    for entry in book {
        if entry.moves.len() != board.stone_count() {
            continue;
        }
        for sym in Symmetry::ALL {
            let mut all_match = true;
            for (idx, &m) in entry.moves.iter().enumerate() {
                let expected_color = if idx % 2 == 0 {
                    Color::Black
                } else {
                    Color::White
                };
                let mapped = sym.apply(m, 15);
                if board.get(mapped) != Cell::Stone(expected_color) {
                    all_match = false;
                    break;
                }
            }
            if all_match {
                return Some((entry, sym));
            }
        }
    }
    None
}
