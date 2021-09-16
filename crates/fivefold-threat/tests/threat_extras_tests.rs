use fivefold_core::{Board, Color, Coord, RuleProfile, RuleProfileId};
use fivefold_threat::{
    analyze_defense_cover, compute_conspiracy_bounds, evaluate_counterexample_suite,
    export_proof_dag_dot, solve_pns, solve_vcf, PnsLimits, ProofStatus, VcfLimits,
};

#[test]
fn counterexample_suite_proves_profile_divergences() {
    let cases = evaluate_counterexample_suite();
    assert_eq!(cases.len(), 3);

    // Overline: Freestyle wins, Exact-5 & Renju do not.
    assert!(matches!(cases[0].freestyle_status, ProofStatus::ProvedWin { .. }));
    assert!(!cases[0].exact5_status.is_proved());
    assert!(!cases[0].renju_status.is_proved());

    // 3x3: Freestyle & Exact-5 win, Renju does not.
    assert!(matches!(cases[1].freestyle_status, ProofStatus::ProvedWin { .. }));
    assert!(matches!(cases[1].exact5_status, ProofStatus::ProvedWin { .. }));
    assert!(!cases[1].renju_status.is_proved());

    // Foul trap: Renju White wins, Freestyle & Exact-5 do not.
    assert!(!cases[2].freestyle_status.is_proved());
    assert!(!cases[2].exact5_status.is_proved());
    assert!(matches!(cases[2].renju_status, ProofStatus::ProvedWin { .. }));

    let dot = export_proof_dag_dot(&cases[2].certificates[2]);
    assert!(dot.contains("digraph ProofDag"));
}

#[test]
fn pns_solves_5x5_and_defense_cover_detects_double_threat() {
    let p5 = RuleProfile::from_id(RuleProfileId::SmallFreestyle5);
    let mut b5 = Board::for_profile(&p5).unwrap();
    for &(r, c, col) in &[
        (2, 1, Color::Black),
        (2, 2, Color::Black),
        (2, 3, Color::Black),
        (0, 4, Color::Black),
        (1, 4, Color::Black),
        (3, 4, Color::Black),
        (0, 0, Color::White),
        (0, 1, Color::White),
        (4, 0, Color::White),
        (4, 1, Color::White),
        (1, 1, Color::White),
        (3, 1, Color::White),
    ] {
        b5.place_stone(Coord::new(r, c), col).unwrap();
    }
    let cert = solve_pns(
        "pns-5x5",
        &mut b5,
        &p5,
        "free",
        Color::Black,
        PnsLimits {
            max_nodes: 25_000,
            time_limit_ms: 1_500,
            exhaustive: true,
        },
    );
    assert!(matches!(
        cert.status,
        ProofStatus::ProvedWin {
            winning_move: Some(Coord { row: 2, col: 4 }),
            ..
        }
    ));
    let _ = compute_conspiracy_bounds(&mut b5, &p5, Color::Black, 200);

    // Double disjoint threats require >= 2 cover squares.
    let free = RuleProfile::from_id(RuleProfileId::Freestyle15);
    let mut bf = Board::for_profile(&free).unwrap();
    for c in 1..=4 {
        bf.place_stone(Coord::new(2, c), Color::Black).unwrap();
    }
    for c in 8..=11 {
        bf.place_stone(Coord::new(10, c), Color::Black).unwrap();
    }
    let cov = analyze_defense_cover(&mut bf, &free, Color::Black);
    assert!(cov.unblockable_by_single_move);
    assert!(cov.minimum_cover_size >= 2);
    let _ = solve_vcf("dot-check", &mut bf, &free, "free", Color::Black, VcfLimits::default());
}
