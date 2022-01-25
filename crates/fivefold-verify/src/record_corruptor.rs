use serde::{Deserialize, Serialize};

use fivefold_core::{
    parse_psq_with_profile, parse_sgf_with_profile, validate_and_replay_record, Action, Coord,
    FivefoldRecord, RuleProfile, RuleProfileId,
};

use self::certificate_tamper_suite::evaluate_tampered_certificate_rejections;

mod certificate_tamper_suite {
    use fivefold_core::{Board, Color, Coord, RuleProfile, RuleProfileId};
    use fivefold_threat::{solve_vcf, ProofNodeKind, VcfLimits};

    use crate::proof_checker::verify_proof_certificate;

    pub fn evaluate_tampered_certificate_rejections() -> Vec<(String, bool, String)> {
        let prof = RuleProfile::from_id(RuleProfileId::Freestyle15);
        let mut board = Board::for_profile(&prof).unwrap();
        for &(r, c, col) in &[
            (7, 4, Color::White),
            (7, 5, Color::Black),
            (7, 6, Color::Black),
            (7, 7, Color::Black),
            (5, 8, Color::Black),
            (4, 8, Color::Black),
        ] {
            let _ = board.place_stone(Coord::new(r, c), col);
        }
        let base = solve_vcf("corruptor-base", &mut board, &prof, "free", Color::Black, VcfLimits::default());
        let mut results = Vec::new();

        // Mutation A: Corrupt sha256 digest without re-hashing.
        let mut bad_digest = base.clone();
        bad_digest.sha256_digest = "0".repeat(64);
        let ra = verify_proof_certificate(&bad_digest);
        results.push(("bad_sha256_digest".to_string(), !ra.passed, format!("{:?}", ra.failure_kind)));

        // Mutation B: Swap to Renju profile where double-three or rule diverges or fake root stones.
        let mut swapped_profile = base.clone();
        swapped_profile.profile_slug = "unknown-profile".to_string();
        swapped_profile = swapped_profile.finalize_hash();
        let rb = verify_proof_certificate(&swapped_profile);
        results.push(("unknown_profile_slug".to_string(), !rb.passed, format!("{:?}", rb.failure_kind)));

        // Mutation C: Replace an internal node with ProvedDraw claim on a 15x15 Win cert.
        let mut flipped_leaf = base.clone();
        if let Some(node) = flipped_leaf
            .dag
            .nodes
            .iter_mut()
            .find(|n| n.node_kind == ProofNodeKind::TerminalWin)
        {
            node.node_kind = ProofNodeKind::TerminalDraw;
        }
        flipped_leaf = flipped_leaf.finalize_hash();
        let rc = verify_proof_certificate(&flipped_leaf);
        results.push(("terminal_win_flipped_to_draw".to_string(), !rc.passed, format!("{:?}", rc.failure_kind)));

        results
    }
}

/// Outcome of one adversarial corruption probe against record parser / validator / verifier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorruptionProbeResult {
    pub case_id: String,
    pub target_subsystem: String,
    pub rejected_as_expected: bool,
    pub observed_detail: String,
}

/// Rollup report for the full adversarial corruption & boundary-rejection suite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorruptionSuiteReport {
    pub total_probes: usize,
    pub rejected_count: usize,
    pub all_rejected: bool,
    pub probes: Vec<CorruptionProbeResult>,
}

/// Executes a suite of adversarial mutations on PSQ, SGF, `FivefoldRecord`, and
/// `ProofCertificate` inputs to verify strict rejection with explicit error diagnostics.
pub fn run_adversarial_corruption_suite() -> CorruptionSuiteReport {
    let mut probes = Vec::new();
    let swap2 = RuleProfile::from_id(RuleProfileId::StandardSwap2);
    let _renju = RuleProfile::from_id(RuleProfileId::RenjuRifDirect);

    // 1. Record post-five continuation must be rejected cleanly.
    let post_win_rec = FivefoldRecord {
        schema_version: "1.0.0".to_string(),
        record_id: "corrupt-post-win".to_string(),
        profile_slug: "freestyle".to_string(),
        profile_version: RuleProfile::from_id(RuleProfileId::Freestyle15).version,
        opening_phase: "free".to_string(),
        board_size: 15,
        initial_stones: Vec::new(),
        actions: vec![
            Action::PlaceStone { coord: Coord::new(7, 5) },
            Action::PlaceStone { coord: Coord::new(8, 5) },
            Action::PlaceStone { coord: Coord::new(7, 6) },
            Action::PlaceStone { coord: Coord::new(8, 6) },
            Action::PlaceStone { coord: Coord::new(7, 7) },
            Action::PlaceStone { coord: Coord::new(8, 7) },
            Action::PlaceStone { coord: Coord::new(7, 8) },
            Action::PlaceStone { coord: Coord::new(8, 8) },
            Action::PlaceStone { coord: Coord::new(7, 9) }, // Black wins!
            Action::PlaceStone { coord: Coord::new(0, 0) }, // Illegal post-terminal continuation
        ],
        allow_foul_loss: false,
        expected_outcome: None,
        source_note: "adversarial post-win".to_string(),
    };
    let r1 = validate_and_replay_record(&post_win_rec);
    probes.push(CorruptionProbeResult {
        case_id: "record-post-win-continuation".to_string(),
        target_subsystem: "validate_and_replay_record".to_string(),
        rejected_as_expected: r1.is_err(),
        observed_detail: r1.err().map_or_else(|| "accepted".to_string(), |e| e.to_string()),
    });

    // 2. Occupied square replay corruption.
    let dup_rec = FivefoldRecord {
        schema_version: "1.0.0".to_string(),
        record_id: "corrupt-occupied".to_string(),
        profile_slug: "freestyle".to_string(),
        profile_version: RuleProfile::from_id(RuleProfileId::Freestyle15).version,
        opening_phase: "free".to_string(),
        board_size: 15,
        initial_stones: Vec::new(),
        actions: vec![
            Action::PlaceStone { coord: Coord::new(7, 7) },
            Action::PlaceStone { coord: Coord::new(7, 7) },
        ],
        allow_foul_loss: false,
        expected_outcome: None,
        source_note: "adversarial occupied".to_string(),
    };
    let r2 = validate_and_replay_record(&dup_rec);
    probes.push(CorruptionProbeResult {
        case_id: "record-occupied-overlap".to_string(),
        target_subsystem: "validate_and_replay_record".to_string(),
        rejected_as_expected: r2.is_err(),
        observed_detail: r2.err().map_or_else(|| "accepted".to_string(), |e| e.to_string()),
    });

    // 3. Swap2 record with wrong action in choice phase.
    let swap2_bad_phase = FivefoldRecord {
        schema_version: "1.0.0".to_string(),
        record_id: "corrupt-swap2-phase".to_string(),
        profile_slug: "standard-swap2".to_string(),
        profile_version: swap2.version,
        opening_phase: "swap2".to_string(),
        board_size: 15,
        initial_stones: Vec::new(),
        actions: vec![
            Action::PlaceStone { coord: Coord::new(7, 7) },
            Action::PlaceStone { coord: Coord::new(7, 8) },
            Action::PlaceStone { coord: Coord::new(8, 8) },
            // Missing SwapChoice before 4th placement!
            Action::PlaceStone { coord: Coord::new(6, 7) },
        ],
        allow_foul_loss: false,
        expected_outcome: None,
        source_note: "missing swap choice".to_string(),
    };
    let r3 = validate_and_replay_record(&swap2_bad_phase);
    probes.push(CorruptionProbeResult {
        case_id: "swap2-missing-choice-phase".to_string(),
        target_subsystem: "validate_and_replay_record".to_string(),
        rejected_as_expected: r3.is_err(),
        observed_detail: r3.err().map_or_else(|| "accepted".to_string(), |e| e.to_string()),
    });

    // 4. PSQ out-of-bounds coordinate rejection.
    let bad_psq = "Piskvorky 15x15, 0:0, 0\n99,99,1000\n-1\n";
    let r4 = parse_psq_with_profile(bad_psq, "corrupt-psq", Some("freestyle"));
    probes.push(CorruptionProbeResult {
        case_id: "psq-out-of-bounds-coord".to_string(),
        target_subsystem: "parse_psq_with_profile".to_string(),
        rejected_as_expected: r4.is_err(),
        observed_detail: r4.err().map_or_else(|| "accepted".to_string(), |e| e.to_string()),
    });

    // 5. SGF missing rule / unclosed tag rejection.
    let bad_sgf = "(;GM[4]SZ[15];B[hh];W[hg]";
    let r5 = parse_sgf_with_profile(bad_sgf, "corrupt-sgf", Some("renju-rif"));
    probes.push(CorruptionProbeResult {
        case_id: "sgf-missing-closing-paren".to_string(),
        target_subsystem: "parse_sgf_with_profile".to_string(),
        rejected_as_expected: r5.is_err(),
        observed_detail: r5.err().map_or_else(|| "accepted".to_string(), |e| e.to_string()),
    });

    // 6. ProofCertificate tamper suite checks.
    for (case_id, rejected, detail) in evaluate_tampered_certificate_rejections() {
        probes.push(CorruptionProbeResult {
            case_id,
            target_subsystem: "verify_proof_certificate".to_string(),
            rejected_as_expected: rejected,
            observed_detail: detail,
        });
    }

    let rejected_count = probes.iter().filter(|p| p.rejected_as_expected).count();
    let total_probes = probes.len();
    CorruptionSuiteReport {
        total_probes,
        rejected_count,
        all_rejected: rejected_count == total_probes,
        probes,
    }
}
