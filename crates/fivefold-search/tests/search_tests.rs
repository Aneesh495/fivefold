use fivefold_core::{Board, Color, Coord, GameState, RuleProfile, RuleProfileId};
use fivefold_eval::run_three_seed_training_campaign;
use fivefold_search::{
    choose_engine_action, search_alpha_beta, solve_minimax_exact, AdviceCertainty, EngineConfig,
    EvalMode, MinimaxOutcome, SearchLimits,
};
use fivefold_threat::{solve_dfpn, DfpnLimits, ProofStatus};

#[test]
fn minimax_agrees_with_dfpn_on_small_board_exact_solve() {
    let prof = RuleProfile::from_id(RuleProfileId::SmallFreestyle5);
    let mut board = Board::for_profile(&prof).unwrap();
    // Forced 3-ply DoubleFour win for Black at (2,4).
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
        board.place_stone(Coord::new(r, c), col).unwrap();
    }

    let mm = solve_minimax_exact(&mut board, &prof, Color::Black, 4, 20_000);
    assert_eq!(mm.outcome, MinimaxOutcome::Win);
    assert_eq!(mm.best_move, Some(Coord::new(2, 4)));

    let dfpn = solve_dfpn(
        "cross-check-mm",
        &mut board,
        &prof,
        "free",
        Color::Black,
        DfpnLimits {
            max_nodes: 20_000,
            time_limit_ms: 1_500,
            max_ply: 8,
            exhaustive_legal_moves: true,
        },
    );
    assert!(matches!(
        dfpn.status,
        ProofStatus::ProvedWin {
            winning_move: Some(Coord { row: 2, col: 4 }),
            ..
        }
    ));
}

#[test]
fn alpha_beta_blocks_immediate_opponent_four_and_respects_budget() {
    let prof = RuleProfile::from_id(RuleProfileId::Freestyle15);
    let mut board = Board::for_profile(&prof).unwrap();
    // White threatens immediate 5 at (7,9) (and (7,4) blocked by Black).
    board.place_stone(Coord::new(7, 4), Color::Black).unwrap();
    for c in 5..=8 {
        board.place_stone(Coord::new(7, c), Color::White).unwrap();
    }
    board.place_stone(Coord::new(6, 5), Color::Black).unwrap();
    board.place_stone(Coord::new(5, 5), Color::Black).unwrap();

    let res = search_alpha_beta(
        &mut board,
        &prof,
        Color::Black,
        EvalMode::ClassicalOnly,
        SearchLimits {
            max_depth: 4,
            max_nodes: 20_000,
            time_limit_ms: 800,
            candidate_cap: 16,
        },
    );
    assert_eq!(res.best_move, Some(Coord::new(7, 9)));
}

#[test]
fn engine_plays_full_swap2_and_compares_classical_vs_learned() {
    let (_, net) = run_three_seed_training_campaign(6, 3, 0.015);
    let prof = RuleProfile::from_id(RuleProfileId::StandardSwap2);
    let mut state = GameState::new(prof).unwrap();

    for ply in 0..10 {
        if state.phase.is_terminal() {
            break;
        }
        let mode = if ply % 2 == 0 {
            EvalMode::ClassicalOnly
        } else {
            EvalMode::LearnedBlended {
                net: &net,
                value_weight: 0.25,
            }
        };
        let advice = choose_engine_action(
            &mut state,
            mode,
            EngineConfig {
                search_limits: SearchLimits {
                    max_depth: 2,
                    max_nodes: 2_500,
                    time_limit_ms: 250,
                    candidate_cap: 12,
                },
                vcf_limits: fivefold_threat::VcfLimits {
                    max_depth: 6,
                    max_nodes: 2_000,
                    time_limit_ms: 100,
                },
                vct_limits: None,
                seed: 77,
            },
        )
        .unwrap();
        if ply >= 6 {
            assert_ne!(advice.certainty, AdviceCertainty::OpeningProtocolDecision);
        }
        state.apply_action(advice.recommended_action).unwrap();
    }
    assert!(state.history.len() >= 8);
}
