use fivefold_core::{
    audit_renju_board, classify_rif_three_stone_opening, compare_profile_legality_on_board,
    decode_compact_fen, encode_compact_fen, parse_algebraic_move_sequence, rif_26_openings,
    Action, Board, BoardGeometry, Color, Coord, CoreError, GameState, RuleProfile, RuleProfileId,
    Symmetry, WinRule,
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
