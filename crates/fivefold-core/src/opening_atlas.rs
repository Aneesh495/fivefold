use serde::{Deserialize, Serialize};

use crate::coord::Coord;
use crate::profile::{OpeningProtocol, RuleProfileId};

/// Annotated tournament opening formation archetype used for education, study, and suite seeding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpeningAtlasEntry {
    pub atlas_id: String,
    pub title: String,
    pub protocol: OpeningProtocol,
    pub profile_id: RuleProfileId,
    pub initial_moves: Vec<Coord>,
    pub sharp_tactical_index: u8,
    pub historical_context: String,
    pub key_swap_principle: String,
}

/// Returns a searchable atlas of foundational Gomoku, Swap2, and RIF Renju opening archetypes.
pub fn builtin_opening_atlas() -> Vec<OpeningAtlasEntry> {
    vec![
        OpeningAtlasEntry {
            atlas_id: "atlas-kagetsu-d4".to_string(),
            title: "D4 Kagetsu (Flower Moon) Classical Direct".to_string(),
            protocol: OpeningProtocol::Soosyrv8,
            profile_id: RuleProfileId::RenjuRifSoosyrv8,
            initial_moves: vec![Coord::new(7, 7), Coord::new(6, 7), Coord::new(6, 8)],
            sharp_tactical_index: 9,
            historical_context: "Historically considered one of Black's sharpest direct RIF openings; virtually always neutralized by White move 4 + Soosyrv-8 5th-move balancing.".to_string(),
            key_swap_principle: "Under Soosyrv-8, Seat 2 swaps if Black offers a greedy 4th-move setup or demands wide 5th-move proposals.".to_string(),
        },
        OpeningAtlasEntry {
            atlas_id: "atlas-kensei-d3".to_string(),
            title: "D3 Kensei (Sword Star) Edge-5x5".to_string(),
            protocol: OpeningProtocol::Soosyrv8,
            profile_id: RuleProfileId::RenjuRifSoosyrv8,
            initial_moves: vec![Coord::new(7, 7), Coord::new(6, 7), Coord::new(5, 9)],
            sharp_tactical_index: 7,
            historical_context: "Develops a fast upper-right knight jump while avoiding cramped center collisions.".to_string(),
            key_swap_principle: "Usually triggers 3 to 6 distinct Soosyrv-8 5th-move proposals to counterbalance Black's wing initiative.".to_string(),
        },
        OpeningAtlasEntry {
            atlas_id: "atlas-kyogetsu-d2".to_string(),
            title: "D2 Kyogetsu (Canyon Moon) Attack".to_string(),
            protocol: OpeningProtocol::Soosyrv8,
            profile_id: RuleProfileId::RenjuRifSoosyrv8,
            initial_moves: vec![Coord::new(7, 7), Coord::new(6, 7), Coord::new(5, 8)],
            sharp_tactical_index: 8,
            historical_context: "Builds immediate diagonal potential around H9 while testing White's blocking defense on rank 10.".to_string(),
            key_swap_principle: "Accurate White 4th-move placement around F9 or I10 keeps 5th-move compensation fair.".to_string(),
        },
        OpeningAtlasEntry {
            atlas_id: "atlas-hosei-i4".to_string(),
            title: "I4 Hosei (Star Moon) Indirect".to_string(),
            protocol: OpeningProtocol::Soosyrv8,
            profile_id: RuleProfileId::RenjuRifSoosyrv8,
            initial_moves: vec![Coord::new(7, 7), Coord::new(6, 8), Coord::new(6, 7)],
            sharp_tactical_index: 8,
            historical_context: "Symmetric partner to D4 where Black anchors orthogonally adjacent to H8 against White's I9 diagonal.".to_string(),
            key_swap_principle: "Frequent tournament battleground testing whether Seat 1 proposes deep indirect fifth moves.".to_string(),
        },
        OpeningAtlasEntry {
            atlas_id: "atlas-ryusei-i10".to_string(),
            title: "I10 Ryusei (Meteor) Indirect Counter".to_string(),
            protocol: OpeningProtocol::Soosyrv8,
            profile_id: RuleProfileId::RenjuRifSoosyrv8,
            initial_moves: vec![Coord::new(7, 7), Coord::new(6, 8), Coord::new(8, 6)],
            sharp_tactical_index: 5,
            historical_context: "Places the 3rd stone symmetrically opposite I9 on the main diagonal, yielding wide tactical equality.".to_string(),
            key_swap_principle: "Often accepted directly without early color swapping due to inherent diagonal balance.".to_string(),
        },
        OpeningAtlasEntry {
            atlas_id: "atlas-swap2-wide-knight".to_string(),
            title: "Swap2 Balanced 3-Stone Knight Offset".to_string(),
            protocol: OpeningProtocol::Swap2,
            profile_id: RuleProfileId::StandardSwap2,
            initial_moves: vec![Coord::new(7, 7), Coord::new(6, 8), Coord::new(9, 6)],
            sharp_tactical_index: 4,
            historical_context: "Cornerstone of modern Gomocup / World Championship Swap2 opening theory.".to_string(),
            key_swap_principle: "Forces Seat 2 into a genuine dilemma between TakeWhite, TakeBlack, or placing 2 balancing stones.".to_string(),
        },
        OpeningAtlasEntry {
            atlas_id: "atlas-swap2-split-five".to_string(),
            title: "Swap2 5-Stone Counterweight Structure".to_string(),
            protocol: OpeningProtocol::Swap2,
            profile_id: RuleProfileId::StandardSwap2,
            initial_moves: vec![
                Coord::new(7, 7),
                Coord::new(6, 7),
                Coord::new(8, 8),
                Coord::new(6, 8),
                Coord::new(5, 6),
            ],
            sharp_tactical_index: 5,
            historical_context: "After Seat 2 exercises PlaceTwoMore, a pair of distant balancing intersections equalizes exact-5 race tempo.".to_string(),
            key_swap_principle: "Seat 1 chooses the color whose fourth-move extension avoids letting White take double-three tempo.".to_string(),
        },
        OpeningAtlasEntry {
            atlas_id: "atlas-freestyle-classical".to_string(),
            title: "Freestyle Direct Opening Tension".to_string(),
            protocol: OpeningProtocol::Free,
            profile_id: RuleProfileId::Freestyle15,
            initial_moves: vec![Coord::new(7, 7), Coord::new(7, 8)],
            sharp_tactical_index: 7,
            historical_context: "Traditional un-swapped Gomoku start demonstrating first-player tempo when 6+ overlines are also legal.".to_string(),
            key_swap_principle: "Black must watch overline parity against exact-5 profiles, making Freestyle vs Exact-5 comparison vivid.".to_string(),
        },
    ]
}

/// Filters `builtin_opening_atlas()` by protocol and minimum sharpness rating.
pub fn filter_opening_atlas(
    protocol: Option<OpeningProtocol>,
    min_sharpness: u8,
) -> Vec<OpeningAtlasEntry> {
    builtin_opening_atlas()
        .into_iter()
        .filter(|e| {
            protocol.map_or(true, |p| e.protocol == p) && e.sharp_tactical_index >= min_sharpness
        })
        .collect()
}
