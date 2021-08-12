use fivefold_core::{Color, Coord, RuleProfile, RuleProfileId};

use crate::dto::PracticePuzzle;

/// Built-in curated tactical & rule-nuance practice puzzles across profiles.
pub fn builtin_practice_puzzles() -> Vec<PracticePuzzle> {
    let renju = RuleProfile::from_id(RuleProfileId::RenjuRifDirect);
    let free = RuleProfile::from_id(RuleProfileId::Freestyle15);
    let small5 = RuleProfile::from_id(RuleProfileId::SmallFreestyle5);

    vec![
        PracticePuzzle {
            puzzle_id: "renju-apparent-3x3-resolution".to_string(),
            title: "Apparent vs Real 3x3 in RIF Renju".to_string(),
            category: "RIF Renju Legality".to_string(),
            profile_slug: renju.slug.clone(),
            profile_version: renju.version.clone(),
            description: "Black considers playing H8 (7,7), which looks like an intersecting 3x3. Because promoting the horizontal three at G8 (7,6) triggers a 4x4 foul, H8 is actually LEGAL.".to_string(),
            to_move: Color::Black,
            stones: vec![
                (Coord::new(7, 5), Color::Black),
                (Coord::new(7, 8), Color::Black),
                (Coord::new(5, 7), Color::Black),
                (Coord::new(6, 7), Color::Black),
                (Coord::new(3, 6), Color::White),
                (Coord::new(4, 6), Color::Black),
                (Coord::new(5, 6), Color::Black),
                (Coord::new(6, 6), Color::Black),
            ],
            expected_best_moves: vec![Coord::new(7, 7)],
            forbidden_trap_squares: vec![Coord::new(7, 6)],
        },
        PracticePuzzle {
            puzzle_id: "renju-foul-defense-trap".to_string(),
            title: "White VCF Exploiting Black 3x3 Foul Defense".to_string(),
            category: "Renju Tactical Proof".to_string(),
            profile_slug: renju.slug.clone(),
            profile_version: renju.version.clone(),
            description: "White plays I8 (7,8) to force Black onto J8 (7,9). In Freestyle Black survives, but in Renju J8 is a forbidden 3x3, giving White an immediate proved win.".to_string(),
            to_move: Color::White,
            stones: vec![
                (Coord::new(7, 4), Color::Black),
                (Coord::new(7, 5), Color::White),
                (Coord::new(7, 6), Color::White),
                (Coord::new(7, 7), Color::White),
                (Coord::new(5, 9), Color::Black),
                (Coord::new(6, 9), Color::Black),
                (Coord::new(8, 10), Color::Black),
                (Coord::new(9, 11), Color::Black),
            ],
            expected_best_moves: vec![Coord::new(7, 8)],
            forbidden_trap_squares: vec![Coord::new(7, 9)],
        },
        PracticePuzzle {
            puzzle_id: "renju-exact5-win-precedence".to_string(),
            title: "Exact-Five Win Overrides Simultaneous Overline".to_string(),
            category: "RIF Renju Precedence".to_string(),
            profile_slug: renju.slug.clone(),
            profile_version: renju.version.clone(),
            description: "Black playing H8 (7,7) creates a horizontal 6-stone overline, which would normally be a foul, except H8 simultaneously completes a vertical exact 5 and wins immediately.".to_string(),
            to_move: Color::Black,
            stones: vec![
                (Coord::new(7, 4), Color::Black),
                (Coord::new(7, 5), Color::Black),
                (Coord::new(7, 6), Color::Black),
                (Coord::new(7, 8), Color::Black),
                (Coord::new(7, 9), Color::Black),
                (Coord::new(3, 7), Color::Black),
                (Coord::new(4, 7), Color::Black),
                (Coord::new(5, 7), Color::Black),
                (Coord::new(6, 7), Color::Black),
                (Coord::new(2, 2), Color::White),
            ],
            expected_best_moves: vec![Coord::new(7, 7)],
            forbidden_trap_squares: vec![],
        },
        PracticePuzzle {
            puzzle_id: "freestyle-lshape-vcf".to_string(),
            title: "Two-Step L-Shape VCF Attack".to_string(),
            category: "Freestyle VCF".to_string(),
            profile_slug: free.slug.clone(),
            profile_version: free.version.clone(),
            description: "Black forces White to block at J8 (7,9) with a ClosedFour at I8 (7,8), then creates an unstoppable StraightFour along column I.".to_string(),
            to_move: Color::Black,
            stones: vec![
                (Coord::new(7, 4), Color::White),
                (Coord::new(7, 5), Color::Black),
                (Coord::new(7, 6), Color::Black),
                (Coord::new(7, 7), Color::Black),
                (Coord::new(5, 8), Color::Black),
                (Coord::new(4, 8), Color::Black),
                (Coord::new(1, 1), Color::White),
                (Coord::new(2, 2), Color::White),
            ],
            expected_best_moves: vec![Coord::new(7, 8)],
            forbidden_trap_squares: vec![],
        },
        PracticePuzzle {
            puzzle_id: "small5-double-four-exact".to_string(),
            title: "5x5 Bounded Exact Double-Four Win".to_string(),
            category: "Small-Board Exact Solve".to_string(),
            profile_slug: small5.slug.clone(),
            profile_version: small5.version.clone(),
            description: "On a 5x5 board, a 6-cell StraightFour cannot fit, so Black wins by building an intersecting Double-Four at E3 (2,4).".to_string(),
            to_move: Color::Black,
            stones: vec![
                (Coord::new(2, 1), Color::Black),
                (Coord::new(2, 2), Color::Black),
                (Coord::new(2, 3), Color::Black),
                (Coord::new(0, 4), Color::Black),
                (Coord::new(1, 4), Color::Black),
                (Coord::new(3, 4), Color::Black),
                (Coord::new(0, 0), Color::White),
                (Coord::new(0, 1), Color::White),
                (Coord::new(4, 0), Color::White),
                (Coord::new(4, 1), Color::White),
                (Coord::new(1, 1), Color::White),
                (Coord::new(3, 1), Color::White),
            ],
            expected_best_moves: vec![Coord::new(2, 4)],
            forbidden_trap_squares: vec![],
        },
    ]
}

/// Curated rights-cleared sample game records for built-in Replay viewer testing.
pub fn builtin_sample_records() -> Vec<fivefold_core::FivefoldRecord> {
    let swap2 = RuleProfile::from_id(RuleProfileId::StandardSwap2);
    let renju = RuleProfile::from_id(RuleProfileId::RenjuRifDirect);

    let swap2_actions = fivefold_core::build_swap2_action_sequence(
        Coord::new(7, 7),
        Coord::new(7, 8),
        Coord::new(8, 8),
        fivefold_core::SwapDecision::PlaceTwoMore,
        Some((
            Coord::new(6, 7),
            Coord::new(8, 6),
            fivefold_core::SwapDecision::TakeWhite,
        )),
        &[
            Coord::new(6, 8),
            Coord::new(9, 7),
            Coord::new(5, 8),
            Coord::new(10, 7),
            Coord::new(9, 9),
        ],
    )
    .unwrap_or_default();

    let mut renju_actions = Vec::new();
    for &(r, c) in &[
        (7u8, 7u8),
        (7, 8),
        (6, 7),
        (8, 8),
        (5, 7),
        (4, 7),
        (8, 7),
        (9, 7),
        (6, 6),
        (5, 5),
    ] {
        renju_actions.push(fivefold_core::Action::PlaceStone {
            coord: Coord::new(r, c),
        });
    }

    vec![
        fivefold_core::FivefoldRecord {
            schema_version: "fivefold-record-v1".to_string(),
            record_id: "sample-swap2-five-stone".to_string(),
            profile_slug: swap2.slug,
            profile_version: swap2.version,
            opening_phase: "swap2".to_string(),
            board_size: 15,
            initial_stones: vec![],
            actions: swap2_actions,
            allow_foul_loss: false,
            expected_outcome: None,
            source_note: "Fivefold rights-cleared Swap2 demonstration record".to_string(),
        },
        fivefold_core::FivefoldRecord {
            schema_version: "fivefold-record-v1".to_string(),
            record_id: "sample-renju-tactical".to_string(),
            profile_slug: renju.slug,
            profile_version: renju.version,
            opening_phase: "free".to_string(),
            board_size: 15,
            initial_stones: vec![],
            actions: renju_actions,
            allow_foul_loss: false,
            expected_outcome: None,
            source_note: "Fivefold rights-cleared RIF Renju sample record".to_string(),
        },
    ]
}
