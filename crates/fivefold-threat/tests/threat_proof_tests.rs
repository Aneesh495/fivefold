use fivefold_core::{Board, Color, Coord, RuleProfile, RuleProfileId};
use fivefold_threat::{
    analyze_threats, solve_dfpn, solve_vcf, solve_vct, DfpnLimits, ProofStatus, VcfLimits,
    VctLimits,
};

fn setup(profile: RuleProfileId, stones: &[(u8, u8, Color)]) -> (RuleProfile, Board) {
    let prof = RuleProfile::from_id(profile);
    let mut board = Board::for_profile(&prof).unwrap();
    for &(r, c, color) in stones {
        board.place_stone(Coord::new(r, c), color).unwrap();
    }
    (prof, board)
}

#[test]
fn multi_step_vcf_and_counterwin_guard() {
    // Black has a 2-step VCF:
    // Step 1: (7,8) makes ClosedFour along row 7? Wait: let's build clean L-shaped VCF:
    // Row 7: B at (7,5),(7,6),(7,7), W blocks (7,4) -> playing (7,8) makes ClosedFour forcing (7,9)!
    // Col 9: B at (5,9),(6,9),(8,9) -> after W blocks (7,9)? Wait, W blocks (7,9), so Black needs
    // another 4! Put B at (8,8),(9,8),(10,8) -> after (7,8) is placed, col 8 has 4! Wait, that's
    // already DoubleFour! Let's make a genuine 2-step VCF:
    // Move 1: (7,8) forms ClosedFour horizontally with (7,5)(7,6)(7,7), W blocked (7,4), so W MUST play (7,9).
    // Move 2: (6,8) forms StraightFour vertically with (7,8) + (5,8),(4,8) — open at (3,8) and (8,8)!
    let (prof, mut board) = setup(
        RuleProfileId::Freestyle15,
        &[
            (7, 4, Color::White),
            (7, 5, Color::Black),
            (7, 6, Color::Black),
            (7, 7, Color::Black),
            (5, 8, Color::Black),
            (4, 8, Color::Black),
            // Give White non-threatening stones elsewhere
            (1, 1, Color::White),
            (2, 2, Color::White),
        ],
    );

    let cert = solve_vcf(
        "test-vcf-2step",
        &mut board,
        &prof,
        "free",
        Color::Black,
        VcfLimits::default(),
    );
    match &cert.status {
        ProofStatus::ProvedWin {
            winner,
            winning_move,
            ..
        } => {
            assert_eq!(*winner, Color::Black);
            assert_eq!(*winning_move, Some(Coord::new(7, 8)));
        }
        other => panic!("expected ProvedWin for VCF, got {other:?}"),
    }

    // Now add a White immediate 5 threat at (10,10)-(10,13) with open (10,14)!
    // Black's (7,8) is only a ClosedFour, so White will counterwin at (10,14) instead of blocking (7,9)!
    let mut counter_board = board.clone();
    for c in 10..=13 {
        counter_board
            .place_stone(Coord::new(10, c), Color::White)
            .unwrap();
    }
    let counter_cert = solve_vcf(
        "test-vcf-counterwin-blocked",
        &mut counter_board,
        &prof,
        "free",
        Color::Black,
        VcfLimits::default(),
    );
    assert!(
        !counter_cert.status.is_proved(),
        "VCF must fail when opponent has an immediate counter-five: {:?}",
        counter_cert.status
    );
}

#[test]
fn vct_open_three_into_vcf() {
    // Open three at (7,7) -> (7,5),(7,6),(7,7) (all open), plus vertical (5,8),(6,8).
    // Playing (7,7)? Wait: (7,5),(7,6) with (7,7) makes OpenThree on row 7, AND (7,7) connects with
    // (6,7),(5,7)? Better: put (7,5),(7,6) and (5,8),(6,8) and (8,5),(9,5).
    // Play (7,7) -> row 7 becomes .XXX. (OpenThree), forcing W to block at (7,4) or (7,8) or (7,3)...
    // Put (6,9),(5,10) Black and (6,7) Black and (8,7) Black? Let's craft a clean VCT:
    // Black at (7,5), (7,6). Open three by playing (7,7).
    // Also Black at (5,7), (6,7) -> playing (7,7) would be 3x3 (fine in Freestyle, illegal in Renju!).
    // Better: make it legal in BOTH Freestyle and Renju:
    // B at (7,5), (7,6), (4,8), (5,8), (6,8)? Wait, (7,8) is a 4!
    // Put B at (7,5), (7,6) [open both sides], and B at (5,8), (6,8), and B at (4,7), (5,7)? No.
    // Put B at (7,5), (7,6) and W at (7,4), no then closed.
    // Clean VCT legal in Renju too:
    // Move 1: B plays (7,7) making OpenThree on row 7 with (7,5),(7,6) [no 3x3].
    // Regardless of whether W blocks (7,4) or (7,8), B has (6,6) or (8,6) forming StraightFour with
    // existing (5,5),(6,6)? Let's put B at (5,5), (6,6), (8,8), wait that's already 4.
    // Put B at (5,6), (6,6) and (6,5), (8,7):
    // Wait: if B plays (7,7) [OpenThree with (7,5),(7,6)], W must block at (7,4), (7,3), (7,8), or (7,9).
    // Wait: if B has (5,8), (6,8), (8,8), (3,8)=W -> if W blocks (7,4), B plays (7,8) making StraightFour!
    // What if W blocks (7,8)? Then B has (8,5), (9,5), (6,5) -> Wait: (6,5)+(7,5)+(8,5)+(9,5) is ALREADY 4!
    // Instead put B at (8,5), (9,5), (10,5), W at (11,5) -> ClosedFour at (7,5) already. Put B at (8,4),(9,4),(10,4), W at (11,4) -> playing (7,4) is ClosedFour forcing (6,4)?
    // Even simpler: if W blocks (7,8), B plays (7,4) making (7,4)(7,5)(7,6)(7,7) = StraightFour! Wait: (7,4) is W's block!
    // If W blocks (7,8), B has (6,4),(5,4),(4,4) so playing (7,4) makes ClosedFour forcing (8,4) -> wait, if B plays (7,4) with (6,4)(5,4)(4,4), that's StraightFour if (3,4) and (8,4) are open!
    // Let's verify!
    // B stones: (7,5), (7,6) [need (7,7) for OpenThree]
    // B stones: (4,4), (5,4), (6,4) [Wait: (4,4)(5,4)(6,4) is already OpenThree; add W at (3,4) so it's NOT open three! Then (7,4) only makes ClosedFour forcing (8,4)? No, let's put B at (5,4),(6,4) and B at (4,6),(5,6)? Wait: if W blocks (7,8), B plays (7,4) with (7,5)(7,6)(7,7) -> (7,3) and (7,8) blocked!]
    // Simple 2-ply VCT:
    // B: (7,5), (7,6), (6,7), (5,8), (8,6) -> wait:
    // If B plays (7,7), row 7 is . . X X X . .
    // Also B has (5,9), (6,8) [so (7,7) ALSO has (5,9)(6,8)(7,7) -> wait that's 3x3!].
    // To avoid 3x3, give B a diagonal CLOSED 3 or make (6,8) blocked by W at (4,10) -> then (5,9)(6,8)(7,7) is NOT open three, wait: if B plays (8,6) it's 4!
    // Yes!! Put W at (4,10), B at (5,9), (6,8), (7,5), (7,6)!
    // Wait: if B plays (7,7), B has:
    //   - Horizontal OpenThree: (7,5)(7,6)(7,7)
    //   - DiagUpRight ClosedThree: W(4,10)-B(5,9)-B(6,8)-B(7,7)
    // Wait: if W blocks row 7 at (7,8) or (7,9), B plays (8,6) making DiagUpRight ClosedFour forcing (9,5) -> and let B have (9,5)? No, let B have (8,7)(9,7) so (8,6) doesn't win yet, or better:
    // Let B have (7,5),(7,6) and (5,5),(6,6) and (8,9),(9,9):
    // In Freestyle, B playing (7,7) creates DoubleThree? Only if (5,5)(6,6)(7,7). What if (5,5),(6,6),(7,7) AND (7,5),(7,6)?
    // Let's test BOTH:
    // 1) Rule-sensitive counterexample: DoubleThree at (7,7) in Freestyle wins via VCT, while in Renju (7,7) is FORBIDDEN!
    let (free_prof, mut free_board) = setup(
        RuleProfileId::Freestyle15,
        &[
            (7, 5, Color::Black),
            (7, 6, Color::Black),
            (5, 5, Color::Black),
            (6, 6, Color::Black),
            (2, 2, Color::White),
            (12, 12, Color::White),
        ],
    );
    let free_vct = solve_vct(
        "vct-free-3x3",
        &mut free_board,
        &free_prof,
        "free",
        Color::Black,
        VctLimits {
            max_depth: 6,
            max_nodes: 30_000,
            time_limit_ms: 1_500,
            vcf_leaf_depth: 8,
        },
    );
    assert!(
        matches!(free_vct.status, ProofStatus::ProvedWin { .. }),
        "Freestyle must prove VCT win via 3x3 at (7,7): {:?}",
        free_vct.status
    );

    let (renju_prof, mut renju_board) = setup(
        RuleProfileId::RenjuRifDirect,
        &[
            (7, 5, Color::Black),
            (7, 6, Color::Black),
            (5, 5, Color::Black),
            (6, 6, Color::Black),
            (2, 2, Color::White),
            (12, 12, Color::White),
        ],
    );
    let renju_vct = solve_vct(
        "vct-renju-3x3-blocked",
        &mut renju_board,
        &renju_prof,
        "free",
        Color::Black,
        VctLimits {
            max_depth: 4,
            max_nodes: 5_000,
            time_limit_ms: 800,
            vcf_leaf_depth: 6,
        },
    );
    assert!(
        !renju_vct.status.is_proved(),
        "Renju must NOT prove a Black win using forbidden 3x3 at (7,7): {:?}",
        renju_vct.status
    );
}

#[test]
fn renju_foul_defense_trap_vcf_counterexample() {
    // Classic rule-sensitive counterexample:
    // White plays (7,8) creating a ClosedFour (7,5..7,8) with (7,4) blocked by Black?
    // Wait: White at (7,5),(7,6),(7,7), Black at (7,4).
    // White plays (7,8) -> ClosedFour forcing Black to play at (7,9).
    // Make (7,9) a FORBIDDEN double-three (3x3) for Black!
    // Put Black stones at (5,9),(6,9) and (8,10),(9,11)!
    // Wait: at (7,9), Black has vertical (5,9)(6,9)(7,9) AND anti-diag (7,9)(8,10)? Wait (7,9) + (1,-1) is (8,8), or (+1,+1) is (8,10)!
    // Yes! DiagDownRight: (7,9), (8,10), (9,11)!
    // Under Freestyle: Black legally plays (7,9) and survives (White's 1-move VCF fails).
    // Under Renju: Black's ONLY defense (7,9) is a forbidden 3x3, so White wins IMMEDIATELY!
    let stones = [
        (7, 4, Color::Black),
        (7, 5, Color::White),
        (7, 6, Color::White),
        (7, 7, Color::White),
        // Black stones making (7,9) a 3x3 foul:
        (5, 9, Color::Black),
        (6, 9, Color::Black),
        (8, 10, Color::Black),
        (9, 11, Color::Black),
    ];

    let (renju_prof, mut renju_board) = setup(RuleProfileId::RenjuRifDirect, &stones);
    let renju_vcf = solve_vcf(
        "renju-foul-trap",
        &mut renju_board,
        &renju_prof,
        "free",
        Color::White,
        VcfLimits {
            max_depth: 4,
            max_nodes: 5_000,
            time_limit_ms: 1_000,
        },
    );
    assert!(
        matches!(
            renju_vcf.status,
            ProofStatus::ProvedWin {
                winner: Color::White,
                winning_move: Some(Coord { row: 7, col: 8 }),
                ..
            }
        ),
        "Renju White must win immediately via foul-defense trap at (7,8): {:?}",
        renju_vcf.status
    );

    let (free_prof, mut free_board) = setup(RuleProfileId::Freestyle15, &stones);
    let free_vcf = solve_vcf(
        "freestyle-same-board-no-trap",
        &mut free_board,
        &free_prof,
        "free",
        Color::White,
        VcfLimits {
            max_depth: 4,
            max_nodes: 5_000,
            time_limit_ms: 1_000,
        },
    );
    assert!(
        !free_vcf.status.is_proved(),
        "Freestyle White must NOT win at (7,8) because Black legally blocks at (7,9): {:?}",
        free_vcf.status
    );
}

#[test]
fn dfpn_solves_bounded_small_board_endgame_and_analyzes_overlaps() {
    // 5x5 board with a forced Black Double-Four win in 3 plies via DFPN exhaustive search
    // (note: 5x5 cannot fit a 6-cell StraightFour, so forced wins require a Double-Four fork).
    let (prof, mut board) = setup(
        RuleProfileId::SmallFreestyle5,
        &[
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
        ],
    );
    let analysis = analyze_threats(&mut board, &prof, Color::Black);
    assert!(!analysis.attacker_threats.is_empty());

    let cert = solve_dfpn(
        "dfpn-5x5-win",
        &mut board,
        &prof,
        "free",
        Color::Black,
        DfpnLimits {
            max_nodes: 50_000,
            time_limit_ms: 2_000,
            max_ply: 10,
            exhaustive_legal_moves: true,
        },
    );
    assert!(
        matches!(
            cert.status,
            ProofStatus::ProvedWin {
                winner: Color::Black,
                winning_move: Some(Coord { row: 2, col: 4 }),
                ..
            }
        ),
        "5x5 DFPN must prove Black win at (2,4): {:?}",
        cert.status
    );
    assert!(!cert.dag.nodes.is_empty());

    // Also test a blocked 5x5 endgame where Black cannot possibly win -> DFPN proves ProvedLoss (no win).
    let (prof2, mut draw_board) = setup(
        RuleProfileId::SmallFreestyle5,
        &[
            (0, 0, Color::White),
            (0, 4, Color::White),
            (1, 1, Color::White),
            (1, 3, Color::White),
            (2, 2, Color::White),
            (3, 1, Color::White),
            (3, 3, Color::White),
            (4, 0, Color::White),
            (4, 4, Color::White),
            (0, 2, Color::Black),
            (2, 0, Color::Black),
            (2, 4, Color::Black),
            (4, 2, Color::Black),
            (1, 2, Color::Black),
            (3, 2, Color::Black),
            (2, 1, Color::Black),
            (2, 3, Color::Black),
        ],
    );
    let loss_cert = solve_dfpn(
        "dfpn-5x5-no-win",
        &mut draw_board,
        &prof2,
        "free",
        Color::Black,
        DfpnLimits {
            max_nodes: 50_000,
            time_limit_ms: 2_000,
            max_ply: 10,
            exhaustive_legal_moves: true,
        },
    );
    assert!(
        matches!(loss_cert.status, ProofStatus::ProvedLoss { .. }),
        "5x5 DFPN must prove Black cannot win on blocked board: {:?}",
        loss_cert.status
    );
}
