use fivefold_core::{Action, Board, Color, Coord, GameState, RuleProfile, RuleProfileId};
use fivefold_search::{
    deduplicate_root_moves_by_d4, evaluate_swap_decision, rank_soosyrv_fifth_proposals,
    resolve_tempo_race, run_controlled_search, run_parallel_root_search, run_puct_guide,
    run_search_kernel_microbenchmark, search_aspiration_pvs, search_threat_quiescence,
    solve_small_board_cross_checked, AspirationConfig, BoundedEndgameDb, EvalMode, PuctConfig,
    SearchLimits, TablebaseVerdict, TimeManagerConfig, TtBoundKind, TtSlotEntry,
    TwoTierTranspositionTable,
};
use fivefold_threat::ProofStatus;

#[test]
fn swap_evaluator_and_soosyrv_ranking_work_end_to_end() {
    let swap2 = RuleProfile::from_id(RuleProfileId::StandardSwap2);
    let mut s2 = GameState::new(swap2).unwrap();
    for &(r, c) in &[(7, 7), (7, 8), (8, 8)] {
        s2.apply_action(Action::PlaceStone { coord: Coord::new(r, c) }).unwrap();
    }
    let eval_rep = evaluate_swap_decision(
        &mut s2,
        EvalMode::ClassicalOnly,
        SearchLimits {
            max_depth: 2,
            max_nodes: 2_000,
            time_limit_ms: 150,
            candidate_cap: 12,
        },
    );
    assert!(eval_rep.rationale.len() > 10);

    let soosyrv = RuleProfile::from_id(RuleProfileId::RenjuRifSoosyrv8);
    let mut sr = GameState::new(soosyrv).unwrap();
    for act in [
        Action::PlaceStone { coord: Coord::new(7, 7) },
        Action::PlaceStone { coord: Coord::new(6, 7) },
        Action::PlaceStone { coord: Coord::new(5, 7) },
        Action::SwapChoice { decision: fivefold_core::SwapDecision::TakeWhite },
        Action::PlaceStone { coord: Coord::new(8, 8) },
        Action::SwapChoice { decision: fivefold_core::SwapDecision::TakeBlack },
    ] {
        sr.apply_action(act).unwrap();
    }
    let ranked = rank_soosyrv_fifth_proposals(&mut sr, EvalMode::ClassicalOnly, 5);
    assert!(!ranked.is_empty());
    assert!(ranked.len() <= 5);
}

#[test]
fn quiescence_and_small_board_exact_cross_check() {
    let p5 = RuleProfile::from_id(RuleProfileId::SmallFreestyle5);
    let empty_b5 = Board::for_profile(&p5).unwrap();
    // On empty 5x5, 25 squares collapse to 6 canonical D4 orbits!
    let orbits = deduplicate_root_moves_by_d4(&empty_b5, &p5);
    assert_eq!(orbits.len(), 6);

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
    let q = search_threat_quiescence(&mut b5, &p5, Color::Black, 4);
    assert!(q.score_cp >= 80_000);

    let rep = solve_small_board_cross_checked(&mut b5, &p5, Color::Black, 6);
    assert!(rep.minimax_agrees);
    assert!(matches!(rep.dfpn_status, ProofStatus::ProvedWin { .. }));

    let mut db = BoundedEndgameDb::new(&p5);
    let inserted = db
        .solve_and_insert(&mut b5, &p5, Color::Black, 6, 10_000)
        .unwrap();
    assert_eq!(inserted.verdict, TablebaseVerdict::Win);
    assert_eq!(db.entry_count(), 1);
    let looked = db.lookup(&b5, Color::Black).unwrap();
    assert_eq!(looked.0, TablebaseVerdict::Win);

    let ctrl = run_controlled_search(
        &mut b5,
        &p5,
        Color::Black,
        EvalMode::ClassicalOnly,
        12,
        TimeManagerConfig {
            base_ms: 200,
            max_depth_cap: 4,
            ..Default::default()
        },
    );
    assert_eq!(ctrl.best_move, Some(Coord::new(2, 4)));
    assert!(!ctrl.iterations.is_empty());

    let puct = run_puct_guide(&mut b5, &p5, Color::Black, None, PuctConfig::default());
    assert_eq!(puct.best_move, Some(Coord::new(2, 4)));

    let mut tt = TwoTierTranspositionTable::with_bucket_pow2(8);
    tt.store(
        TtSlotEntry {
            key_hi: 11,
            key_lo: 22,
            best_move: Some(Coord::new(2, 4)),
            score_cp: 99_500,
            depth: 5,
            bound: TtBoundKind::Exact,
            age: 0,
        },
        3,
    );
    let hit = tt.probe(11, 22, 3).unwrap();
    assert_eq!(hit.score_cp, 99_500);
    assert_eq!(tt.telemetry().hits, 1);

    let par = run_parallel_root_search(
        &mut b5,
        &p5,
        Color::Black,
        None,
        4,
        SearchLimits {
            max_depth: 3,
            max_nodes: 2_000,
            time_limit_ms: 150,
            candidate_cap: 12,
        },
    );
    assert_eq!(par.best_move, Some(Coord::new(2, 4)));

    let asp = search_aspiration_pvs(&mut b5, &p5, Color::Black, AspirationConfig::default());
    assert_eq!(asp.best_move, Some(Coord::new(2, 4)));

    let bench = run_search_kernel_microbenchmark();
    assert_eq!(bench.fixtures_evaluated, 3);

    let race = resolve_tempo_race(&mut b5, &p5, Color::Black);
    assert!(race.static_bonus_cp >= 35_000);
}
