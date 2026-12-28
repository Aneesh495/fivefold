use fivefold_core::{
    analyze_board_spatial, analyze_quadrant_balance, audit_renju_board, build_threat_matrix,
    builtin_opening_atlas, catalog_rif_openings_with_signatures,
    check_opening_balance_invariants, classify_rif_three_stone_opening,
    compare_profile_legality_on_board, decode_board_binary, decode_compact_fen,
    encode_board_binary, encode_compact_fen, export_annotated_sgf, filter_distinct_d4_proposals,
    filter_opening_atlas, find_fork_intersections, format_gomocup_xy, generate_legal_candidates,
    inspect_square_geometry, parse_algebraic_move_sequence, parse_gomocup_board_block,
    parse_gomocup_line, render_ascii_board, rif_26_openings, summarize_tournament_fairness,
    validate_soosyrv_proposals_distinct, validate_swap2_three_stone_opening,
    verify_all_renju_curriculum_cases, verify_d4_group_axioms, Action, Board, BoardGeometry,
    CandidateGenPolicy, Color, Coord, CoreError, DiffTape, GameState, GomocupCommand, RuleProfile,
    RuleProfileId, SgfExportOptions, Symmetry, VariationTree, WinRule,
};

#[test]
fn geometry_counts_exact_572_windows_on_15x15() {
    let geom = BoardGeometry::for_size(15);
    assert_eq!(geom.windows.len(), 572);
    let mut b = Board::for_profile(&RuleProfile::from_id(RuleProfileId::Freestyle15)).unwrap();
    b.place_stone(Coord::new(7, 7), Color::Black).unwrap();
    b.place_stone(Coord::new(7, 8), Color::White).unwrap();
    let stats = geom.analyze_windows(&b, WinRule::FiveOrMore, WinRule::FiveOrMore);
    assert_eq!(stats.total_five_windows, 572);
    assert!(stats.dead_windows > 0);
}

#[test]
fn rif_26_openings_match_modulo_d4_symmetry() {
    let catalog = rif_26_openings();
    assert_eq!(catalog.len(), 26);

    let prof = RuleProfile::from_id(RuleProfileId::RenjuRifDirect);
    for entry in &catalog {
        let mut board = Board::for_profile(&prof).unwrap();
        let sym = Symmetry::Rot90;
        board.place_stone(sym.apply(entry.move1, 15), Color::Black).unwrap();
        board.place_stone(sym.apply(entry.move2, 15), Color::White).unwrap();
        board.place_stone(sym.apply(entry.move3, 15), Color::Black).unwrap();

        let matched = classify_rif_three_stone_opening(&board).expect("must classify rotated opening");
        assert_eq!(matched.entry.code, entry.code);
    }
}

#[test]
fn compact_fen_roundtrip_and_strict_rejections() {
    let prof = RuleProfile::from_id(RuleProfileId::StandardSwap2);
    let mut state = GameState::new(prof).unwrap();
    for act in parse_algebraic_move_sequence("H8 H9 I8", 15).unwrap() {
        state.apply_action(act).unwrap();
    }
    let fen = encode_compact_fen(&state);
    let decoded = decode_compact_fen(&fen).unwrap();
    assert_eq!(decoded.board.cells(), state.board.cells());
    assert_eq!(decoded.phase, state.phase);

    assert!(matches!(
        decode_compact_fen("ff1:freestyle::p1:X:15/15/15/15/15/15/15/15/15/15/15/15/15/15/15"),
        Err(CoreError::MissingOpeningPhase)
    ));
}

#[test]
fn renju_board_audit_and_profile_divergence_summary() {
    let prof = RuleProfile::from_id(RuleProfileId::RenjuRifDirect);
    let mut board = Board::for_profile(&prof).unwrap();
    for &(r, c, col) in &[
        (7, 4, Color::Black),
        (7, 5, Color::Black),
        (7, 6, Color::Black),
        (7, 8, Color::Black),
        (7, 9, Color::Black),
        (5, 5, Color::Black),
        (5, 6, Color::Black),
        (3, 7, Color::Black),
        (4, 7, Color::Black),
    ] {
        board.place_stone(Coord::new(r, c), col).unwrap();
    }
    let audit = audit_renju_board(&mut board, &prof);
    assert!(audit.overlines.contains(&Coord::new(7, 7)));

    let div = compare_profile_legality_on_board(&mut board);
    assert!(div.freestyle_winning_moves.contains(&Coord::new(7, 7)));
    assert!(div.exact5_non_winning_overlines.contains(&Coord::new(7, 7)));
    assert!(div.renju_forbidden_moves.contains(&Coord::new(7, 7)));
    let _ = Action::PlaceStone { coord: Coord::new(0, 0) };
}

#[test]
fn diff_tape_variation_tree_and_threat_matrix_roundtrip() {
    let profile = RuleProfile::from_id(RuleProfileId::RenjuRifDirect);
    let moves = vec![
        (Coord::new(7, 7), Color::Black),
        (Coord::new(7, 8), Color::White),
        (Coord::new(6, 7), Color::Black),
        (Coord::new(8, 8), Color::White),
        (Coord::new(5, 7), Color::Black),
        (Coord::new(8, 7), Color::White),
        (Coord::new(6, 6), Color::Black),
    ];
    let tape = DiffTape::from_moves(&profile, &moves, 2).unwrap();
    let final_hash = tape.verify_integrity().unwrap();
    let b5 = tape.materialize_at(5).unwrap();
    assert_eq!(b5.stone_count(), 5);
    let b7 = tape.materialize_at(7).unwrap();
    assert_eq!(b7.stone_count(), 7);
    let _ = final_hash;

    let mut tree = VariationTree::new(&profile);
    let n1 = tree.add_child(0, Coord::new(7, 7), Color::Black, "tengen", Some(15)).unwrap();
    let n2 = tree.add_child(n1, Coord::new(7, 8), Color::White, "direct", Some(0)).unwrap();
    let _b_a = tree.add_child(n2, Coord::new(6, 7), Color::Black, "main", Some(20)).unwrap();
    let _b_b = tree.add_child(n2, Coord::new(5, 7), Color::Black, "side", Some(-10)).unwrap();
    assert_eq!(tree.summarize_branches().len(), 2);
    assert!(tree.to_sgf().contains("GM[4]FF[4]SZ[15]"));

    let mut board = tape.materialize_at(7).unwrap();
    let matrix = build_threat_matrix(&mut board, &profile, 16);
    assert!(!matrix.top_intersections.is_empty());
    let ascii = render_ascii_board(&board, Some(Coord::new(7, 7)));
    assert!(ascii.contains('#'));
}

#[test]
fn opening_validator_enforces_d4_distinct_proposals_and_swap2() {
    let swap2_ok = validate_swap2_three_stone_opening(
        15,
        &[Coord::new(7, 7), Coord::new(6, 8), Coord::new(9, 6)],
    )
    .unwrap();
    assert!(swap2_ok.compliant);

    let sym_catalog = catalog_rif_openings_with_signatures();
    assert_eq!(sym_catalog.len(), 26);

    let mut board = Board::new(15, WinRule::ExactlyFive, WinRule::ExactlyFive).unwrap();
    board.place_stone(Coord::new(7, 7), Color::Black).unwrap();
    // (6, 7) and (8, 7) are vertically symmetric across row 7 on a board with only H8!
    let err = validate_soosyrv_proposals_distinct(
        &board,
        &[Coord::new(6, 7), Coord::new(8, 7)],
        2,
    )
    .unwrap_err();
    assert!(matches!(err, CoreError::OpeningConstraint { .. }));

    let filtered = filter_distinct_d4_proposals(
        &board,
        &[Coord::new(6, 7), Coord::new(8, 7), Coord::new(7, 8), Coord::new(6, 8)],
    );
    assert_eq!(filtered.len(), 2);
}

#[test]
fn renju_curriculum_gomocup_and_spatial_metrics_pass() {
    let curr = verify_all_renju_curriculum_cases();
    assert!(curr.failures.is_empty(), "curriculum failures: {:?}", curr.failures);
    assert_eq!(curr.passed_cases, curr.total_cases);

    let start = parse_gomocup_line("START 15", 15).unwrap();
    assert_eq!(start, GomocupCommand::Start { board_size: 15 });
    let turn = parse_gomocup_line("TURN 7,7", 15).unwrap();
    assert_eq!(turn, GomocupCommand::Turn { coord: Coord::new(7, 7) });
    assert_eq!(format_gomocup_xy(Coord::new(7, 8)), "8,7");
    let blk = parse_gomocup_board_block(&["7,7,1", "8,7,2", "DONE"], 15, false).unwrap();
    assert!(matches!(blk, GomocupCommand::Board { .. }));

    let mut b = Board::new(15, WinRule::ExactlyFive, WinRule::ExactlyFive).unwrap();
    b.place_stone(Coord::new(7, 7), Color::Black).unwrap();
    b.place_stone(Coord::new(7, 8), Color::Black).unwrap();
    b.place_stone(Coord::new(2, 2), Color::White).unwrap();
    let sp = analyze_board_spatial(&b, 10);
    assert_eq!(sp.black_clusters.len(), 1);
    assert_eq!(sp.white_clusters.len(), 1);
    assert!(!sp.top_influence_squares.is_empty());

    let geom_insp = inspect_square_geometry(&b, Coord::new(7, 9), Color::Black);
    assert!(geom_insp.longest_run_if_placed >= 3);
    let _forks = find_fork_intersections(&b, Color::Black);
    let free = RuleProfile::from_id(RuleProfileId::Freestyle15);
    assert!(check_opening_balance_invariants(&b, &free).is_ok());

    let mut gs = GameState::new(free.clone()).unwrap();
    gs.apply_action(Action::PlaceStone { coord: Coord::new(7, 7) }).unwrap();
    gs.apply_action(Action::PlaceStone { coord: Coord::new(7, 8) }).unwrap();
    let exported = export_annotated_sgf(&gs, &SgfExportOptions::default());
    assert!(exported.sgf_text.contains("SZ[15]"));
    let fair = summarize_tournament_fairness(&[gs]);
    assert_eq!(fair.games_analyzed, 1);

    let bin = encode_board_binary(&b, &free);
    let (dec_b, _) = decode_board_binary(&bin.payload_hex).unwrap();
    assert_eq!(dec_b.stone_count(), b.stone_count());

    let cands = generate_legal_candidates(&mut b, &free, Color::Black, CandidateGenPolicy::RadiusTwo, 8);
    assert!(!cands.candidates.is_empty());

    assert!(verify_d4_group_axioms(5));
    let quad = analyze_quadrant_balance(&b);
    assert!(!quad.stabilizer_symmetries.is_empty());
    assert!(builtin_opening_atlas().len() >= 8);
    assert!(!filter_opening_atlas(None, 7).is_empty());
}

#[test]
fn tournament_result_rates_exclude_active_transcripts() {
    let profile = RuleProfile::from_id(RuleProfileId::Freestyle15);
    let mut winner = GameState::new(profile.clone()).unwrap();
    for i in 0..5 {
        winner.apply_action(Action::PlaceStone { coord: Coord::new(7, 3 + i) }).unwrap();
        if i < 4 {
            winner.apply_action(Action::PlaceStone { coord: Coord::new(1, 3 + i) }).unwrap();
        }
    }
    let active = GameState::new(profile).unwrap();
    let result = summarize_tournament_fairness(&[winner, active.clone()]);
    assert_eq!(result.games_analyzed, 2);
    assert_eq!(result.black_wins, 1);
    assert_eq!(result.black_win_rate, 1.0);
    assert_eq!(result.seat1_win_rate, 1.0);
    assert_eq!(result.mean_plies, 4.5);
    let none = summarize_tournament_fairness(&[active]);
    assert_eq!(none.black_win_rate, 0.0);
    assert_eq!(none.seat1_win_rate, 0.0);
}


#[test]
fn failed_move_delta_leaves_fictional_board_unchanged() {
    let profile=RuleProfile::from_id(RuleProfileId::Freestyle15);
    let moves=vec![(Coord::new(7,7),Color::Black)];
    let tape=DiffTape::from_moves(&profile,&moves,2).unwrap();
    let delta=tape.deltas[0].clone();
    let mut board=Board::for_profile(&profile).unwrap();
    let before=board.clone();
    let mut wrong=delta.clone();
    wrong.z_after ^= 1;
    assert!(wrong.apply_forward(&mut board,profile.id).is_err());
    assert_eq!(board,before);
    delta.apply_forward(&mut board,profile.id).unwrap();
    let after=board.clone();
    let mut wrong=delta.clone();
    wrong.z_before ^= 1;
    assert!(wrong.apply_backward(&mut board,profile.id).is_err());
    assert_eq!(board,after);
    delta.apply_backward(&mut board,profile.id).unwrap();
    assert_eq!(board,before);
}

#[test]
fn compact_fen_rejects_terminal_positions_even_with_normal_tag() {
    for grid in [
        "XXXXX/OOOO1/5/5/5",
        "OOOOO/XXXX1/X4/5/5",
        "XXOXX/XXOOO/OXXXO/OOXOX/OOXOX",
    ] {
        let fen = format!("ff1:5x5-freestyle:normal:p1:O:{grid}");
        assert!(matches!(decode_compact_fen(&fen), Err(CoreError::TerminalContinuation)), "{grid}");
    }
    assert!(decode_compact_fen("ff1:5x5-freestyle:normal:p1:X:XXXX1/OOOO1/5/5/5").is_ok());
    assert!(matches!(decode_compact_fen("ff1:5x5-freestyle:normal:p1:X:XXXXX/OOOOO/5/5/5"), Err(CoreError::InconsistentPosition(_))));
}
