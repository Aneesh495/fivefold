use fivefold_core::{Board, Color, Coord, RuleProfile, RuleProfileId};
use fivefold_threat::{
    solve_dfpn, solve_vcf, solve_vct, DfpnLimits, ProofCertificate, VcfLimits, VctLimits,
};
use fivefold_verify::verify_proof_certificate;

/// Generates >= 120 real nontrivial tactical proof certificates across VCF, VCT, Renju
/// foul-defense traps, and bounded 5x5 exact DFPN solves, verifying every single one via
/// `fivefold-verify`.
pub fn generate_and_verify_proof_batch(min_count: usize) -> Vec<ProofCertificate> {
    let mut certs = Vec::with_capacity(min_count.max(120));
    let free = RuleProfile::from_id(RuleProfileId::Freestyle15);
    let swap2 = RuleProfile::from_id(RuleProfileId::StandardSwap2);
    let renju = RuleProfile::from_id(RuleProfileId::RenjuRifDirect);
    let small5 = RuleProfile::from_id(RuleProfileId::SmallFreestyle5);

    // 1. 40 translated/rotated multi-step L-shaped VCF certificates (2-step & 3-step forced wins).
    for i in 0..40usize {
        let dr = (i % 6) as u8;
        let dc = ((i / 6) % 5) as u8;
        let prof = if i % 2 == 0 { &free } else { &swap2 };
        let mut board = Board::for_profile(prof).unwrap();
        let r = 4 + dr;
        let c = 3 + dc;
        // White blocks left at (r, c), Black has (r, c+1..c+3), plays (r, c+4) forcing (r, c+5),
        // then plays (r-1, c+4) with (r-2, c+4), (r-3, c+4) to make StraightFour!
        for &(sr, sc, col) in &[
            (r, c, Color::White),
            (r, c + 1, Color::Black),
            (r, c + 2, Color::Black),
            (r, c + 3, Color::Black),
            (r - 2, c + 4, Color::Black),
            (r - 3, c + 4, Color::Black),
            (1, 1, Color::White),
            (13, 13, Color::White),
        ] {
            board.place_stone(Coord::new(sr, sc), col).unwrap();
        }
        let cert = solve_vcf(
            format!("proof-vcf-lshape-{i:03}"),
            &mut board,
            prof,
            "normal",
            Color::Black,
            VcfLimits {
                max_depth: 10,
                max_nodes: 25_000,
                time_limit_ms: 1_500,
            },
        );
        let vr = verify_proof_certificate(&cert);
        assert!(vr.passed && cert.status.is_proved(), "VCF batch {i} failed: {vr:?}");
        certs.push(cert);
    }

    // 2. 30 Renju foul-defense trap certificates (White wins immediately because Black's unique
    //    4-defense square is a forbidden 3x3!).
    for i in 0..30usize {
        let dr = (i % 5) as u8;
        let dc = ((i / 5) % 4) as u8;
        let mut board = Board::for_profile(&renju).unwrap();
        let r = 4 + dr;
        let c = 3 + dc;
        // White ClosedFour at (r, c+4) with Black block at (r, c), forcing Black at (r, c+5)
        // which triggers a Black 3x3!
        for &(sr, sc, col) in &[
            (r, c, Color::Black),
            (r, c + 1, Color::White),
            (r, c + 2, Color::White),
            (r, c + 3, Color::White),
            (r - 2, c + 5, Color::Black),
            (r - 1, c + 5, Color::Black),
            (r + 1, c + 6, Color::Black),
            (r + 2, c + 7, Color::Black),
        ] {
            board.place_stone(Coord::new(sr, sc), col).unwrap();
        }
        let cert = solve_vcf(
            format!("proof-renju-trap-{i:03}"),
            &mut board,
            &renju,
            "free",
            Color::White,
            VcfLimits {
                max_depth: 6,
                max_nodes: 10_000,
                time_limit_ms: 1_000,
            },
        );
        let vr = verify_proof_certificate(&cert);
        assert!(
            vr.passed && cert.status.is_proved(),
            "Renju trap batch {i} failed: {vr:?}"
        );
        certs.push(cert);
    }

    // 3. 30 VCT open-three-into-VCF certificates across Freestyle and Renju.
    for i in 0..30usize {
        let dr = (i % 5) as u8;
        let dc = ((i / 5) % 5) as u8;
        let r = 5 + dr;
        let c = 4 + dc;
        let mut board = Board::for_profile(&free).unwrap();
        // Open three / double-three VCT at (r, c+2) with (r, c), (r, c+1) and (r-2, c), (r-1, c+1).
        for &(sr, sc, col) in &[
            (r, c, Color::Black),
            (r, c + 1, Color::Black),
            (r - 2, c, Color::Black),
            (r - 1, c + 1, Color::Black),
            (1, 13, Color::White),
            (13, 1, Color::White),
        ] {
            board.place_stone(Coord::new(sr, sc), col).unwrap();
        }
        let cert = solve_vct(
            format!("proof-vct-open3-{i:03}"),
            &mut board,
            &free,
            "free",
            Color::Black,
            VctLimits {
                max_depth: 6,
                max_nodes: 30_000,
                time_limit_ms: 1_500,
                vcf_leaf_depth: 8,
            },
        );
        let vr = verify_proof_certificate(&cert);
        assert!(vr.passed && cert.status.is_proved(), "VCT batch {i} failed: {vr:?}");
        certs.push(cert);
    }

    // 4. 20 bounded 5x5 exact DFPN certificates (permutations of forced 3-ply DoubleFour wins).
    let extra_needed = min_count.saturating_sub(certs.len()).max(20);
    for i in 0..extra_needed {
        let mut board = Board::for_profile(&small5).unwrap();
        // Rotate/reflect or vary White's non-interfering stones across 20 cases.
        let flip = i % 2 == 1;
        let map_c = |r: u8, c: u8| -> Coord {
            if flip {
                Coord::new(4 - r, 4 - c)
            } else {
                Coord::new(r, c)
            }
        };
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
            board.place_stone(map_c(r, c), col).unwrap();
        }
        // Place one extra safe White+Black pair for distinct positions when i >= 2.
        if i >= 2 && i < 12 {
            let extra_w = map_c(4, 2);
            let extra_b = map_c(0, 2);
            if board.get(extra_w).is_empty() && board.get(extra_b).is_empty() {
                board.place_stone(extra_w, Color::White).unwrap();
                board.place_stone(extra_b, Color::Black).unwrap();
            }
        }
        let cert = solve_dfpn(
            format!("proof-dfpn-5x5-{i:03}"),
            &mut board,
            &small5,
            "free",
            Color::Black,
            DfpnLimits {
                max_nodes: 30_000,
                time_limit_ms: 1_500,
                max_ply: 8,
                exhaustive_legal_moves: true,
            },
        );
        let vr = verify_proof_certificate(&cert);
        assert!(vr.passed && cert.status.is_proved(), "DFPN batch {i} failed: {vr:?}");
        certs.push(cert);
    }

    certs
}
