use serde::{Deserialize, Serialize};

use crate::board::Board;
use crate::coord::{Cell, Color, Coord, Symmetry};

/// Family of an official 3-stone RIF Renju opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RifOpeningFamily {
    Direct,
    Indirect,
}

/// Entry in the 26-opening RIF Renju catalog (anchored at H8 center on 15x15).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RifOpeningEntry {
    pub code: String,
    pub name: String,
    pub japanese_name: String,
    pub family: RifOpeningFamily,
    pub move1: Coord,
    pub move2: Coord,
    pub move3: Coord,
    pub balance_note: String,
}

/// Classification result when matching a board against the RIF 26-opening catalog modulo D4.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RifOpeningMatch {
    pub entry: RifOpeningEntry,
    pub matched_symmetry: Symmetry,
}

/// Returns the canonical 26 RIF Renju 3-stone openings on 15x15 (center H8 = `(7, 7)`).
///
/// Direct openings place move 2 orthogonally at H9 `(6, 7)`; Indirect openings place move 2
/// diagonally at I9 `(6, 8)`. Move 3 lies in the 5x5 box `(5..=9, 5..=9)` deduplicated under D4.
pub fn rif_26_openings() -> Vec<RifOpeningEntry> {
    let m1 = Coord::new(7, 7); // H8
    let direct_m2 = Coord::new(6, 7); // H9 (orthogonal)
    let indirect_m2 = Coord::new(6, 8); // I9 (diagonal)

    // 13 Direct openings (D1..D13)
    let direct_specs = [
        ("D1", "Chosei", "Long Star", (5, 7), "Direct vertical extension toward Black's 2nd row."),
        ("D2", "Kyogetsu", "Canyon Moon", (5, 8), "Aggressive direct attack near upper-right quadrant."),
        ("D3", "Kensei", "Sword Star", (5, 9), "Sharp corner-5x5 extension; favors balanced Soosyrv swaps."),
        ("D4", "Kagetsu", "Flower Moon", (6, 8), "Classical strong Black opening; frequently balanced via Swap."),
        ("D5", "Zangetsu", "Waning Moon", (6, 9), "Wide knight-like direct 3rd move."),
        ("D6", "Ugetsu", "Rain Moon", (7, 8), "Compact triangle around center."),
        ("D7", "Kingetsu", "Gold Moon", (7, 9), "Horizontal extension alongside center H8."),
        ("D8", "Shogetsu", "Pine Moon", (8, 8), "Lower-right diagonal counter-balance."),
        ("D9", "Kyugetsu", "Hill Moon", (8, 9), "Asymmetric mid-distance direct line."),
        ("D10", "Shingetsu", "New Moon", (9, 8), "Lower knight jump against H9."),
        ("D11", "Zokugetsu", "Cloud Moon", (9, 9), "Wide diagonal counter-extension."),
        ("D12", "Kangetsu", "Cold Moon", (8, 7), "Symmetric vertical split on H7."),
        ("D13", "Suigetsu", "Water Moon", (9, 7), "Distant opposite-axis direct placement."),
    ];

    // 13 Indirect openings (I1..I13): canonical half-plane r + c <= 14 around H8-I9 diagonal
    let indirect_specs = [
        ("I1", "Kansei", "Cold Star", (5, 9), "Extended diagonal line along main anti-diagonal."),
        ("I2", "Keigetsu", "Stream Moon", (5, 8), "Close upper support to I9."),
        ("I3", "Myogetsu", "Bright Moon", (5, 7), "Central knight-step indirect opening."),
        ("I4", "Shagetsu", "Slant Moon", (5, 6), "Cross-axis pressure on H8-I9."),
        ("I5", "Gogetsu", "Gorge Moon", (5, 5), "Opposite-diagonal symmetric indirect line."),
        ("I6", "Sogetsu", "Frost Moon", (6, 7), "Tight wedge against White I9."),
        ("I7", "Ryogetsu", "Ridge Moon", (6, 6), "Symmetric upper-left counterweight."),
        ("I8", "Kogetsu", "Mirror Moon", (6, 5), "Left-flank knight pressure."),
        ("I9", "Chogetsu", "Long Moon", (7, 6), "Horizontal pressure toward center."),
        ("I10", "Sangetsu", "Mountain Moon", (7, 5), "Distant left-axis indirect extension."),
        ("I11", "Sosei", "Twin Star", (8, 6), "Lower-left flank support."),
        ("I12", "Kosei", "Solitary Star", (8, 5), "Lower-left knight indirect line."),
        ("I13", "Yugetsu", "Evening Moon", (9, 5), "Opposite anti-diagonal corner anchor."),
    ];

    let mut out = Vec::with_capacity(26);
    for (code, name, jp, (r, c), note) in direct_specs {
        out.push(RifOpeningEntry {
            code: code.to_string(),
            name: name.to_string(),
            japanese_name: jp.to_string(),
            family: RifOpeningFamily::Direct,
            move1: m1,
            move2: direct_m2,
            move3: Coord::new(r, c),
            balance_note: note.to_string(),
        });
    }
    for (code, name, jp, (r, c), note) in indirect_specs {
        out.push(RifOpeningEntry {
            code: code.to_string(),
            name: name.to_string(),
            japanese_name: jp.to_string(),
            family: RifOpeningFamily::Indirect,
            move1: m1,
            move2: indirect_m2,
            move3: Coord::new(r, c),
            balance_note: note.to_string(),
        });
    }
    out
}

/// Attempts to match a 15x15 board containing exactly 2 Black stones and 1 White stone
/// against the 26 RIF Renju opening catalog modulo D4 symmetries around H8.
pub fn classify_rif_three_stone_opening(board: &Board) -> Option<RifOpeningMatch> {
    if board.size() != 15 || board.stone_count() != 3 {
        return None;
    }
    let mut blacks = Vec::new();
    let mut whites = Vec::new();
    for r in 0..15u8 {
        for c in 0..15u8 {
            let coord = Coord::new(r, c);
            match board.get(coord) {
                Cell::Stone(Color::Black) => blacks.push(coord),
                Cell::Stone(Color::White) => whites.push(coord),
                Cell::Empty => {}
            }
        }
    }
    if blacks.len() != 2 || whites.len() != 1 {
        return None;
    }
    let center = Coord::new(7, 7);
    if !blacks.contains(&center) {
        return None;
    }

    let entries = rif_26_openings();
    for entry in entries {
        for sym in Symmetry::ALL {
            let m1 = sym.apply(entry.move1, 15);
            let m2 = sym.apply(entry.move2, 15);
            let m3 = sym.apply(entry.move3, 15);
            if whites[0] == m2 && blacks.contains(&m1) && blacks.contains(&m3) {
                return Some(RifOpeningMatch {
                    entry,
                    matched_symmetry: sym,
                });
            }
        }
    }
    None
}
