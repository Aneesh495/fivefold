use std::fs;
use fivefold_arena::{
    build_arena_rollup_report, build_frozen_opening_suite, generate_and_verify_proof_batch,
    run_arena_campaign, run_audit_suite, run_cross_engine_arbiter, run_integrated_demo,
    run_swiss_tournament, write_proof_bundle, ArbiterEngineKind, ArenaConfig, SwissCompetitor,
};
use fivefold_eval::PolicyValueNet;
use fivefold_verify::{run_semantic_negative_controls, verify_bundle_directory};

#[test]
fn demo_and_proof_bundle_with_negative_controls_pass() {
    let tmp = std::env::temp_dir().join("fivefold_arena_test_bundle");
    let _ = fs::remove_dir_all(&tmp);

    let demo = run_integrated_demo(&tmp.join("demo")).unwrap();
    assert!(!demo.renju_forbidden_move_explanation.is_legal);
    assert!(demo.renju_proved_defense_certificate.status.is_proved());

    let ps = write_proof_bundle(&tmp.join("bundle"), 12).unwrap();
    assert!(ps.proofs_passed >= 12);

    let vr = verify_bundle_directory(&tmp.join("bundle"), false);
    assert!(vr.passed, "proof bundle verification failed: {vr:?}");

    let nc = run_semantic_negative_controls(&tmp.join("bundle"), &tmp.join("nc"), false).unwrap();
    assert!(nc.all_passed, "negative controls failed: {nc:?}");
    assert!(nc.passed_controls >= 4);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn audit_and_arena_smoke_pass() {
    let audit = run_audit_suite(99, 60, 120);
    assert!(audit.failures.is_empty(), "audit failures: {:?}", audit.failures);
    assert_eq!(audit.scenarios_passed, audit.scenarios_attempted);
    assert_eq!(audit.frozen_states_passed, audit.frozen_states_attempted);

    let batch = generate_and_verify_proof_batch(12);
    assert!(batch.len() >= 12);

    let net = PolicyValueNet::init_seeded("smoke-net", 101, 0.01);
    let arena = run_arena_campaign(
        &net,
        ArenaConfig {
            total_games: 10,
            seed: 55,
            search_depth: 1,
            max_nodes_per_move: 120,
            time_limit_ms_per_move: 20,
            max_plies_per_game: 16,
        },
    );
    assert_eq!(arena.games_completed, 10);
    assert_eq!(arena.illegal_moves_observed, 0);

    let rollup = build_arena_rollup_report(&arena);
    assert_eq!(rollup.games_completed, 10);
    assert!(rollup.csv_table.contains("profile,games"));

    let suite = build_frozen_opening_suite(42);
    assert!(suite.lines.len() >= 30);
    assert_eq!(suite.suite_sha256.len(), 64);

    let arb = run_cross_engine_arbiter(
        ArbiterEngineKind::LearnedAlphaBeta,
        ArbiterEngineKind::PuctPolicyGuide,
        &net,
        2,
        14,
    );
    assert_eq!(arb.total_games, 4);

    let swiss = run_swiss_tournament(
        fivefold_core::RuleProfileId::Freestyle15,
        &[
            SwissCompetitor {
                competitor_id: "c1".to_string(),
                display_name: "Classical D2".to_string(),
                use_learned: false,
                use_puct: false,
                depth: 1,
                max_nodes: 120,
            },
            SwissCompetitor {
                competitor_id: "l1".to_string(),
                display_name: "Learned D2".to_string(),
                use_learned: true,
                use_puct: false,
                depth: 1,
                max_nodes: 120,
            },
        ],
        &net,
        2,
        12,
    );
    assert_eq!(swiss.games_played, 2);
}
