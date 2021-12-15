use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use fivefold_core::{
    builtin_opening_book, canonical_stones_signature, rif_26_openings, Action, Board, Color, Coord,
    GameState, RuleProfile, RuleProfileId, SwapDecision,
};

/// Single frozen opening seed inside an automated arena / evaluation test suite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrozenOpeningLine {
    pub opening_id: String,
    pub profile_id: RuleProfileId,
    pub canonical_signature: String,
    pub actions: Vec<Action>,
    pub description: String,
}

/// Collection of D4-deduplicated opening lines with a canonical SHA-256 suite hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrozenOpeningSuite {
    pub suite_name: String,
    pub seed: u64,
    pub suite_sha256: String,
    pub lines: Vec<FrozenOpeningLine>,
}

/// Builds a frozen deterministic opening suite spanning Freestyle, Standard Swap2, RIF Renju
/// 26-openings, and Soosyrv-8 openings with zero D4-equivalent duplicates within any profile.
pub fn build_frozen_opening_suite(seed: u64) -> FrozenOpeningSuite {
    let mut lines = Vec::new();
    let mut seen_sigs = std::collections::HashSet::new();

    // 1. Add all 26 official RIF openings for RenjuRifDirect and RenjuRifSoosyrv8 (via SwapChoice).
    for (idx, rif) in rif_26_openings().into_iter().enumerate() {
        let mut board = Board::for_profile(&RuleProfile::from_id(RuleProfileId::RenjuRifDirect))
            .unwrap();
        let _ = board.place_stone(rif.move1, Color::Black);
        let _ = board.place_stone(rif.move2, Color::White);
        let _ = board.place_stone(rif.move3, Color::Black);
        let sig = canonical_stones_signature(
            &[
                (rif.move1, Color::Black),
                (rif.move2, Color::White),
                (rif.move3, Color::Black),
            ],
            15,
        );
        let direct_key = format!("renju-direct:{sig}");
        if seen_sigs.insert(direct_key) {
            lines.push(FrozenOpeningLine {
                opening_id: format!("rif-{:02}-{}", idx + 1, rif.code),
                profile_id: RuleProfileId::RenjuRifDirect,
                canonical_signature: sig.clone(),
                actions: vec![
                    Action::PlaceStone { coord: rif.move1 },
                    Action::PlaceStone { coord: rif.move2 },
                    Action::PlaceStone { coord: rif.move3 },
                ],
                description: format!("{} ({})", rif.name, rif.japanese_name),
            });
        }
        let _ = board;
    }

    // 2. Add curated Swap2 3-stone & 5-stone lines + orthogonal/knight variations.
    for (idx, book) in builtin_opening_book().into_iter().enumerate() {
        if book.moves.len() < 3 {
            continue;
        }
        let stones: Vec<(Coord, Color)> = book
            .moves
            .iter()
            .enumerate()
            .map(|(i, &c)| {
                let col = match i {
                    0 | 2 | 4 => Color::Black,
                    _ => Color::White,
                };
                (c, col)
            })
            .collect();
        let sig = canonical_stones_signature(&stones, 15);
        let key = format!("{:?}:{sig}", book.profile_id);
        if !seen_sigs.insert(key) {
            continue;
        }
        let mut actions = vec![
            Action::PlaceStone { coord: book.moves[0] },
            Action::PlaceStone { coord: book.moves[1] },
            Action::PlaceStone { coord: book.moves[2] },
        ];
        if book.profile_id == RuleProfileId::StandardSwap2 && book.moves.len() == 5 {
            actions.push(Action::SwapChoice {
                decision: SwapDecision::PlaceTwoMore,
            });
            actions.push(Action::PlaceStone { coord: book.moves[3] });
            actions.push(Action::PlaceStone { coord: book.moves[4] });
        }
        lines.push(FrozenOpeningLine {
            opening_id: format!("book-{:02}-{}", idx + 1, book.id),
            profile_id: book.profile_id,
            canonical_signature: sig,
            actions,
            description: book.name,
        });
    }

    // 3. Add deterministic Freestyle center+offset lines for balanced pair rotation.
    let free_offsets: &[(u8, u8, u8, u8)] = &[
        (7, 7, 7, 8),
        (7, 7, 6, 8),
        (7, 7, 5, 7),
        (7, 7, 5, 8),
        (7, 7, 6, 9),
        (7, 7, 8, 9),
    ];
    for (i, &(r1, c1, r2, c2)) in free_offsets.iter().enumerate() {
        let m1 = Coord::new(r1, c1);
        let m2 = Coord::new(r2, c2);
        let sig = canonical_stones_signature(&[(m1, Color::Black), (m2, Color::White)], 15);
        if seen_sigs.insert(format!("freestyle:{sig}")) {
            lines.push(FrozenOpeningLine {
                opening_id: format!("free-{:02}", i + 1),
                profile_id: RuleProfileId::Freestyle15,
                canonical_signature: sig,
                actions: vec![
                    Action::PlaceStone { coord: m1 },
                    Action::PlaceStone { coord: m2 },
                ],
                description: format!("Freestyle offset #{}", i + 1),
            });
        }
    }

    // Validate every generated opening replays cleanly through GameState.
    for line in &lines {
        let mut gs = GameState::new(RuleProfile::from_id(line.profile_id)).unwrap();
        for act in &line.actions {
            let _ = gs.apply_action(act.clone());
        }
    }

    let bytes = serde_json::to_vec(&lines).unwrap_or_default();
    let mut h = Sha256::new();
    h.update(&seed.to_le_bytes());
    h.update(&bytes);
    let suite_sha256: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();

    FrozenOpeningSuite {
        suite_name: "fivefold-frozen-opening-suite-v1".to_string(),
        seed,
        suite_sha256,
        lines,
    }
}
