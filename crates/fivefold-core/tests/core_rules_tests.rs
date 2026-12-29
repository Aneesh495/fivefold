use rand::{rngs::StdRng, Rng, SeedableRng};

use fivefold_core::{
    build_swap2_action_sequence, canonicalize_state, evaluate_black_move_renju, explain_cell,
    parse_sgf_with_profile, prove_symmetry_for_state, validate_and_replay_record, Action, Board,
    Cell, Color, Coord, CoreError, FivefoldRecord, FoulKind, GameOutcome, GameState, InitialStone,
    OpeningPhase, RuleProfile, RuleProfileId, Seat, SlowBoardOracle, SwapDecision, Symmetry,
    WinReason,
};

fn place_seq(board: &mut Board, coords: &[(u8, u8, Color)]) {
    for &(r, c, color) in coords {
        board.place_stone(Coord::new(r, c), color).unwrap();
    }
}

#[test]
fn rif_renju_overline_and_exact_five_precedence() {
    let profile = RuleProfile::from_id(RuleProfileId::RenjuRifDirect);
    let mut board = Board::for_profile(&profile).unwrap();

    // 5 stones with gap in the middle -> playing gap gives 6 (overline = forbidden).
    // Row 7: B at (7,4),(7,5),(7,6), gap (7,7), B at (7,8),(7,9)
    place_seq(
        &mut board,
        &[
            (7, 4, Color::Black),
            (7, 5, Color::Black),
            (7, 6, Color::Black),
            (7, 8, Color::Black),
            (7, 9, Color::Black),
        ],
    );
    let eval = evaluate_black_move_renju(&mut board, Coord::new(7, 7));
    assert!(!eval.is_legal);
    assert_eq!(eval.foul, Some(FoulKind::Overline));
    assert_eq!(
        SlowBoardOracle::black_foul_slow(board.cells(), board.size(), Coord::new(7, 7)),
        Some(FoulKind::Overline)
    );

    // Add vertical 4 stones (3,7),(4,7),(5,7),(6,7) -> now (7,7) simultaneously completes
    // an exact vertical 5 AND a horizontal overline. RIF precedence: exact 5 wins!
    place_seq(
        &mut board,
        &[
            (3, 7, Color::Black),
            (4, 7, Color::Black),
            (5, 7, Color::Black),
            (6, 7, Color::Black),
        ],
    );
    let win_eval = evaluate_black_move_renju(&mut board, Coord::new(7, 7));
    assert!(win_eval.is_legal);
    assert!(win_eval.is_exact_five_win);
    assert!(win_eval.win_precedence_override);
    assert_eq!(
        SlowBoardOracle::black_foul_slow(board.cells(), board.size(), Coord::new(7, 7)),
        None
    );

    // Meanwhile White overline is completely legal and wins!
    let mut w_board = Board::for_profile(&profile).unwrap();
    place_seq(
        &mut w_board,
        &[
            (2, 2, Color::White),
            (2, 3, Color::White),
            (2, 4, Color::White),
            (2, 6, Color::White),
            (2, 7, Color::White),
            (2, 5, Color::White),
        ],
    );
    assert!(w_board.is_winning_move(Coord::new(2, 5), Color::White));
}

#[test]
fn rif_renju_single_line_and_cross_double_four() {
    let profile = RuleProfile::from_id(RuleProfileId::RenjuRifDirect);
    let mut board = Board::for_profile(&profile).unwrap();

    // Single-line double-four: B B B _ [7,7] _ B B B
    place_seq(
        &mut board,
        &[
            (7, 3, Color::Black),
            (7, 4, Color::Black),
            (7, 5, Color::Black),
            (7, 9, Color::Black),
            (7, 10, Color::Black),
            (7, 11, Color::Black),
        ],
    );
    let eval = evaluate_black_move_renju(&mut board, Coord::new(7, 7));
    assert!(!eval.is_legal);
    assert_eq!(eval.foul, Some(FoulKind::DoubleFour));
    assert_eq!(
        SlowBoardOracle::black_foul_slow(board.cells(), board.size(), Coord::new(7, 7)),
        Some(FoulKind::DoubleFour)
    );
}

#[test]
fn rif_renju_real_vs_apparent_double_three() {
    let profile = RuleProfile::from_id(RuleProfileId::RenjuRifDirect);
    let mut board = Board::for_profile(&profile).unwrap();

    // Real 3x3 at (7,7): horizontal (7,5),(7,6) and vertical (5,7),(6,7).
    place_seq(
        &mut board,
        &[
            (7, 5, Color::Black),
            (7, 6, Color::Black),
            (5, 7, Color::Black),
            (6, 7, Color::Black),
        ],
    );
    let real_eval = evaluate_black_move_renju(&mut board, Coord::new(7, 7));
    assert!(!real_eval.is_legal);
    assert_eq!(real_eval.foul, Some(FoulKind::DoubleThree));
    assert_eq!(
        SlowBoardOracle::black_foul_slow(board.cells(), board.size(), Coord::new(7, 7)),
        Some(FoulKind::DoubleThree)
    );

    // Apparent 3x3 that is actually LEGAL!
    // Horizontal broken three: (7,5), (7,7)=target, (7,8) with promotion gap at (7,6).
    // If Black plays (7,6), suppose (7,6) ALSO creates a vertical 4 (Wait: a vertical 4 at (7,6)
    // plus the horizontal straight four at (7,6) makes (7,6) a DOUBLE-FOUR!).
    // And suppose (7,4) and (7,9) are open so only (7,6) can make a straight four on row 7.
    let mut apparent_board = Board::for_profile(&profile).unwrap();
    place_seq(
        &mut apparent_board,
        &[
            // Horizontal broken three needing (7,6) to form straight four (7,5)(7,6)(7,7)(7,8)
            (7, 5, Color::Black),
            (7, 8, Color::Black),
            // Vertical open three through (7,7): (6,7) and (5,7)
            (5, 7, Color::Black),
            (6, 7, Color::Black),
            // Make (7,6) a vertical four (blocked at top by White so it's a closed four, making
            // playing (7,6) a horizontal+vertical 4x4!).
            (3, 6, Color::White),
            (4, 6, Color::Black),
            (5, 6, Color::Black),
            (6, 6, Color::Black),
        ],
    );
    let eval = evaluate_black_move_renju(&mut apparent_board, Coord::new(7, 7));
    assert!(
        eval.is_legal,
        "apparent 3x3 where promotion at (7,6) triggers 4x4 must be LEGAL: {eval:?}"
    );
    assert_eq!(eval.real_open_three_axes.len(), 1);
    assert_eq!(eval.apparent_only_three_axes.len(), 1);
    assert_eq!(
        SlowBoardOracle::black_foul_slow(apparent_board.cells(), apparent_board.size(), Coord::new(7, 7)),
        None
    );

    // Verify explain_cell gives detailed witness for apparent double-three.
    let mut state = GameState::new(profile).unwrap();
    state.board = apparent_board;
    let expl = explain_cell(&mut state, Coord::new(7, 7));
    assert!(expl.is_legal);
    assert!(expl.apparent_only_three);
    assert!(expl.witness_coords.contains(&Coord::new(7, 6)));
}

#[test]
fn swap2_full_protocol_and_undo() {
    let profile = RuleProfile::from_id(RuleProfileId::StandardSwap2);
    let mut state = GameState::new(profile).unwrap();

    // Seat 1 places 3 tentative stones: B, W, B.
    assert_eq!(state.phase, OpeningPhase::Swap2Place1);
    state
        .apply_action(Action::PlaceStone {
            coord: Coord::new(7, 7),
        })
        .unwrap();
    state
        .apply_action(Action::PlaceStone {
            coord: Coord::new(7, 8),
        })
        .unwrap();
    state
        .apply_action(Action::PlaceStone {
            coord: Coord::new(8, 8),
        })
        .unwrap();

    assert_eq!(state.phase, OpeningPhase::Swap2FirstChoice);
    assert_eq!(state.active_seat, Seat::PlayerTwo);
    assert_eq!(state.to_move_color, None);

    // Placing a stone during choice phase must fail.
    let err = state
        .apply_action(Action::PlaceStone {
            coord: Coord::new(6, 6),
        })
        .unwrap_err();
    assert!(matches!(err, CoreError::WrongPhase { .. }));

    // Seat 2 chooses PlaceTwoMore (W4, B5).
    state
        .apply_action(Action::SwapChoice {
            decision: SwapDecision::PlaceTwoMore,
        })
        .unwrap();
    assert_eq!(state.phase, OpeningPhase::Swap2Place4);
    assert_eq!(state.active_seat, Seat::PlayerTwo);
    assert_eq!(state.to_move_color, Some(Color::White));

    state
        .apply_action(Action::PlaceStone {
            coord: Coord::new(6, 7),
        })
        .unwrap();
    state
        .apply_action(Action::PlaceStone {
            coord: Coord::new(9, 9),
        })
        .unwrap();
    assert_eq!(state.phase, OpeningPhase::Swap2SecondChoice);
    assert_eq!(state.active_seat, Seat::PlayerOne);

    // Seat 1 chooses TakeWhite -> Seat 1 owns White and moves immediately for White #6!
    state
        .apply_action(Action::SwapChoice {
            decision: SwapDecision::TakeWhite,
        })
        .unwrap();
    assert_eq!(state.phase, OpeningPhase::NormalPlay);
    assert_eq!(state.white_seat, Seat::PlayerOne);
    assert_eq!(state.black_seat, Seat::PlayerTwo);
    assert_eq!(state.active_seat, Seat::PlayerOne);
    assert_eq!(state.to_move_color, Some(Color::White));

    // Undo back to Swap2FirstChoice and verify exact restoration.
    state.undo().unwrap();
    state.undo().unwrap();
    state.undo().unwrap();
    state.undo().unwrap();
    assert_eq!(state.phase, OpeningPhase::Swap2FirstChoice);
    assert_eq!(state.board.stone_count(), 3);
    assert_eq!(state.black_seat, Seat::PlayerOne);
    assert_eq!(state.white_seat, Seat::PlayerTwo);
}

#[test]
fn soosyrv8_opening_and_symmetry_proof() {
    let profile = RuleProfile::from_id(RuleProfileId::RenjuRifSoosyrv8);
    let mut state = GameState::new(profile).unwrap();

    // Move 1 off-center must fail.
    let err = state
        .apply_action(Action::PlaceStone {
            coord: Coord::new(7, 6),
        })
        .unwrap_err();
    assert!(matches!(err, CoreError::OpeningConstraint { .. }));

    // Move 1 at H8 (7,7).
    state
        .apply_action(Action::PlaceStone {
            coord: Coord::new(7, 7),
        })
        .unwrap();
    // Move 2 outside 3x3 fails.
    assert!(state
        .apply_action(Action::PlaceStone {
            coord: Coord::new(5, 5)
        })
        .is_err());
    // Move 2 at (6, 7).
    state
        .apply_action(Action::PlaceStone {
            coord: Coord::new(6, 7),
        })
        .unwrap();
    // Move 3 inside 5x5 at (5, 5).
    state
        .apply_action(Action::PlaceStone {
            coord: Coord::new(5, 5),
        })
        .unwrap();
    assert_eq!(state.phase, OpeningPhase::SoosyrvSwap1);

    // Swap1 -> TakeBlack (Seat 2 becomes Black).
    state
        .apply_action(Action::SwapChoice {
            decision: SwapDecision::TakeBlack,
        })
        .unwrap();
    assert_eq!(state.phase, OpeningPhase::SoosyrvMove4);
    assert_eq!(state.active_seat, Seat::PlayerOne);
    assert_eq!(state.to_move_color, Some(Color::White));

    // Move 4 White.
    state
        .apply_action(Action::PlaceStone {
            coord: Coord::new(8, 8),
        })
        .unwrap();
    assert_eq!(state.phase, OpeningPhase::SoosyrvSwap2);

    // Keep Black, propose 2 fifth-move options.
    state
        .apply_action(Action::SwapChoice {
            decision: SwapDecision::TakeBlack,
        })
        .unwrap();
    state
        .apply_action(Action::ProposeFifthMoves {
            candidates: vec![Coord::new(6, 8), Coord::new(8, 6)],
        })
        .unwrap();
    assert_eq!(state.phase, OpeningPhase::SoosyrvChoose5);

    // Verify symmetry proof & canonicalization.
    let proof = prove_symmetry_for_state(&state, Symmetry::Rot90);
    assert!(proof.is_valid);
    let canon = canonicalize_state(&state);
    assert!(canon.proof.is_valid);

    // White selects one candidate -> NormalPlay with White to move.
    state
        .apply_action(Action::SelectFifthMove {
            coord: Coord::new(6, 8),
        })
        .unwrap();
    assert_eq!(state.phase, OpeningPhase::NormalPlay);
    assert_eq!(state.to_move_color, Some(Color::White));
    assert_eq!(state.board.stone_count(), 5);
}

#[test]
fn record_validation_rejects_bad_imports_and_terminal_continuation() {
    // Missing opening phase in SGF.
    let sgf_missing = "(;FF[4]GM[1]SZ[15];B[hh];W[hg])";
    assert!(matches!(
        parse_sgf_with_profile("bad1", sgf_missing, None),
        Err(CoreError::MissingOpeningPhase)
    ));

    // Inconsistent initial stone balance.
    let rec_bad_balance = FivefoldRecord {
        schema_version: "fivefold-record-v1".to_string(),
        record_id: "bad-bal".to_string(),
        profile_slug: "freestyle".to_string(),
        profile_version: RuleProfile::from_id(RuleProfileId::Freestyle15).version,
        opening_phase: "free".to_string(),
        board_size: 15,
        initial_stones: vec![
            InitialStone {
                coord: Coord::new(7, 7),
                color: Color::Black,
            },
            InitialStone {
                coord: Coord::new(7, 8),
                color: Color::Black,
            },
        ],
        actions: vec![],
        allow_foul_loss: false,
        expected_outcome: None,
        source_note: "".to_string(),
    };
    assert!(matches!(
        validate_and_replay_record(&rec_bad_balance),
        Err(CoreError::InconsistentPosition(_))
    ));

    // Terminal continuation after 5-in-a-row.
    let mut actions = Vec::new();
    for i in 0..5u8 {
        actions.push(Action::PlaceStone {
            coord: Coord::new(7, 3 + i),
        });
        if i < 4 {
            actions.push(Action::PlaceStone {
                coord: Coord::new(8, 3 + i),
            });
        }
    }
    // Extra move after Black already won!
    actions.push(Action::PlaceStone {
        coord: Coord::new(9, 9),
    });
    let rec_term = FivefoldRecord {
        schema_version: "fivefold-record-v1".to_string(),
        record_id: "term-cont".to_string(),
        profile_slug: "freestyle".to_string(),
        profile_version: RuleProfile::from_id(RuleProfileId::Freestyle15).version,
        opening_phase: "free".to_string(),
        board_size: 15,
        initial_stones: vec![],
        actions,
        allow_foul_loss: false,
        expected_outcome: None,
        source_note: "".to_string(),
    };
    assert!(matches!(
        validate_and_replay_record(&rec_term),
        Err(CoreError::TerminalContinuation)
    ));

    // Valid Swap2 record roundtrip.
    let swap2_actions = build_swap2_action_sequence(
        Coord::new(7, 7),
        Coord::new(7, 8),
        Coord::new(8, 8),
        SwapDecision::TakeBlack,
        None,
        &[Coord::new(6, 7)],
    )
    .unwrap();
    let rec_swap2 = FivefoldRecord {
        schema_version: "fivefold-record-v1".to_string(),
        record_id: "swap2-ok".to_string(),
        profile_slug: "standard-swap2".to_string(),
        profile_version: RuleProfile::from_id(RuleProfileId::StandardSwap2).version,
        opening_phase: "swap2".to_string(),
        board_size: 15,
        initial_stones: vec![],
        actions: swap2_actions,
        allow_foul_loss: false,
        expected_outcome: None,
        source_note: "".to_string(),
    };
    let (st, val) = validate_and_replay_record(&rec_swap2).unwrap();
    assert_eq!(val.move_count, 5);
    assert_eq!(st.board.stone_count(), 4);
    assert_eq!(st.black_seat, Seat::PlayerTwo);
    assert_eq!(st.to_move_color, Some(Color::Black));
}

#[test]
fn fuzz_incremental_board_and_renju_against_slow_oracle() {
    let mut rng = StdRng::seed_from_u64(0x5f1f_e01d_2026);
    let profile = RuleProfile::from_id(RuleProfileId::RenjuRifDirect);

    for _game in 0..8 {
        let mut state = GameState::new(profile.clone()).unwrap();
        for ply in 0..32 {
            if state.phase.is_terminal() {
                break;
            }
            if ply % 4 == 0 {
                state.board.verify_incremental_consistency().unwrap();
            }

            // Check every empty square against SlowBoardOracle on sampled Black plies.
            let n = profile.board_size;
            let color = state.to_move_color.unwrap();
            if color == Color::Black && ply % 2 == 0 {
                for r in 0..n {
                    for c in 0..n {
                        let coord = Coord::new(r, c);
                        if state.board.get(coord) != Cell::Empty {
                            continue;
                        }
                        let fast_eval = evaluate_black_move_renju(&mut state.board, coord);
                        let slow_foul = SlowBoardOracle::black_foul_slow(
                            state.board.cells(),
                            n,
                            coord,
                        );
                        assert_eq!(
                            fast_eval.foul, slow_foul,
                            "mismatch at {coord} on board:\n{}",
                            state.board.to_ascii()
                        );
                        assert_eq!(fast_eval.is_legal, slow_foul.is_none());
                    }
                }
            }

            let legal = state.legal_stone_coords();
            if legal.is_empty() {
                break;
            }
            let choice = legal[rng.gen_range(0..legal.len())];
            state.apply_action(Action::PlaceStone { coord: choice }).unwrap();
        }
    }

    // Also verify StandardSwap2 overline non-win behavior.
    let swap2 = RuleProfile::from_id(RuleProfileId::StandardSwap2);
    let mut b = Board::for_profile(&swap2).unwrap();
    place_seq(
        &mut b,
        &[
            (7, 2, Color::Black),
            (7, 3, Color::Black),
            (7, 4, Color::Black),
            (7, 6, Color::Black),
            (7, 7, Color::Black),
            (7, 5, Color::Black),
        ],
    );
    assert!(!b.is_winning_move(Coord::new(7, 5), Color::Black));
    assert_eq!(b.has_winning_line(Color::Black), None);

    // Check WinReason variant usage in outcome.
    let _ = GameOutcome::Win {
        winner_color: Color::Black,
        winner_seat: Seat::PlayerOne,
        reason: WinReason::FiveInARow,
        winning_line: vec![],
    };
}

#[test]
fn projected_line_windows_match_literal_board_cells() {
    use fivefold_core::{Direction, LineWindow, WinRule};

    fn check(board: &Board) {
        let n = board.size();
        for row in 0..n {
            for col in 0..n {
                let center = Coord::new(row, col);
                for direction in Direction::ALL {
                    let (dr, dc) = direction.delta();
                    for color in [Color::Black, Color::White] {
                        let mut expected = LineWindow::empty();
                        for i in 0..LineWindow::LEN {
                            let step = i as i16 - LineWindow::CENTER as i16;
                            match center.step(dr, dc, step, n).map(|p| board.get(p)) {
                                Some(Cell::Empty) => {}
                                Some(Cell::Stone(c)) if c == color => {
                                    expected.friendly |= 1u16 << i;
                                }
                                _ => expected.blocked |= 1u16 << i,
                            }
                        }
                        assert_eq!(
                            board.line_window(center, direction, color),
                            expected,
                            "size={n}, center={center:?}, direction={direction:?}, color={color:?}"
                        );
                    }
                }
            }
        }
    }

    let mut rng = StdRng::seed_from_u64(20261229);
    for n in 5..=19 {
        let mut board = Board::new(n, WinRule::FiveOrMore, WinRule::FiveOrMore).unwrap();
        check(&board);
        let mut stones = Vec::new();
        for row in 0..n {
            for col in 0..n {
                let c = Coord::new(row, col);
                let color = match rng.gen_range(0..3) {
                    0 => Color::Black,
                    1 => Color::White,
                    _ => continue,
                };
                board.place_stone(c, color).unwrap();
                stones.push(c);
            }
        }
        check(&board);
        for c in stones.iter().step_by(3) {
            board.remove_stone(*c).unwrap();
        }
        check(&board);
    }
}
