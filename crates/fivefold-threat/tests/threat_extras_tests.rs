use fivefold_core::{Action, Board, Color, Coord, GameState, RuleProfile, RuleProfileId};
use fivefold_threat::{
    analyze_defense_cover, audit_proof_certificate_structure, audit_renju_proof_compliance,
    build_threat_space_graph, canonicalize_proof_certificate, compress_and_narrate_proof,
    compute_conspiracy_bounds, compute_threat_heatmap, evaluate_counterexample_suite,
    explain_tactical_chains, export_proof_dag_dot, inspect_opening_traps,
    lint_proof_certificate_invariants, render_clustered_proof_dot, run_motif_proof_benchmark, solve_pns, solve_threat_tree,
    solve_vcf, verify_defensive_candidates_against_vcf, PnsLimits, ProofStatus, ThreatTreeLimits,
    VcfLimits,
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

#[test]
fn motif_benchmark_threat_tree_and_proof_audit_pass() {
    let bench = run_motif_proof_benchmark();
    assert!(!bench.is_empty());
    for (id, passed, cert) in &bench {
        assert!(*passed, "motif benchmark failed for {id}: {:?}", cert.status);
        let audit = audit_proof_certificate_structure(cert);
        assert!(audit.sha256_valid, "invalid certificate hash for {id}");
        assert!(audit.total_dag_nodes >= 1);
    }

    let free = RuleProfile::from_id(RuleProfileId::Freestyle15);
    let mut b = Board::for_profile(&free).unwrap();
    for &(r, c, col) in &[
        (7, 4, Color::White),
        (7, 5, Color::Black),
        (7, 6, Color::Black),
        (7, 7, Color::Black),
        (5, 8, Color::Black),
        (6, 8, Color::Black),
        (8, 8, Color::Black),
        (4, 8, Color::White),
    ] {
        b.place_stone(Coord::new(r, c), col).unwrap();
    }
    let out = solve_threat_tree(
        "tree-bridge",
        &b,
        &free,
        "normal",
        Color::Black,
        ThreatTreeLimits::default(),
    );
    assert!(matches!(out.certificate.status, ProofStatus::ProvedWin { .. }));
    assert!(!out.trace_steps.is_empty());

    let (canon_cert, stats) = canonicalize_proof_certificate(&out.certificate);
    assert!(stats.canonical_nodes >= 1);
    assert!(render_clustered_proof_dot(&canon_cert).contains("digraph CanonicalProofDag"));

    let heat = compute_threat_heatmap(&mut b, &free, 12);
    assert!(!heat.hot_squares.is_empty());

    let def_suite = verify_defensive_candidates_against_vcf(&mut b, &free, Color::White, 7, 8);
    assert!(!def_suite.entries.is_empty());

    let graph = build_threat_space_graph(&mut b, &free, Color::Black);
    assert!(graph.dot_source.contains("digraph ThreatSpace"));
    assert!(!graph.hitting_set_defenses.is_empty());

    let mut gs = GameState::new(RuleProfile::from_id(RuleProfileId::StandardSwap2)).unwrap();
    gs.apply_action(Action::PlaceStone { coord: Coord::new(7, 7) }).unwrap();
    gs.apply_action(Action::PlaceStone { coord: Coord::new(7, 8) }).unwrap();
    gs.apply_action(Action::PlaceStone { coord: Coord::new(8, 8) }).unwrap();
    let trap = inspect_opening_traps(&gs);
    assert!(!trap.explanation.is_empty());

    let (comp, narration) = compress_and_narrate_proof(&canon_cert, 4);
    assert!(comp.dag.nodes.len() <= canon_cert.dag.nodes.len());
    assert!(!narration.step_by_step_story.is_empty());

    let comp_renju = audit_renju_proof_compliance(&out.certificate);
    assert!(comp_renju.passed);

    let lint = lint_proof_certificate_invariants(&comp);
    assert!(lint.clean, "lint issues: {:?}", lint.issues);

    let chain_rep = explain_tactical_chains(&mut b, &free, Color::Black, 8);
    assert!(chain_rep.markdown_summary.contains("Tactical Threat Chains"));
}
