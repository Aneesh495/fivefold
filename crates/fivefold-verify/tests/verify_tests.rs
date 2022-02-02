use fivefold_core::{Board, Color, Coord, RuleProfile, RuleProfileId};
use fivefold_threat::{
    solve_dfpn, solve_vcf, solve_vct, DfpnLimits, ProofNodeKind, ReductionLemma, VcfLimits,
    VctLimits,
};
use fivefold_verify::{
    audit_builtin_replay_corpus, build_release_manifest, format_sha256sums_txt,
    run_adversarial_corruption_suite, run_oracle_differential_check, verify_proof_certificate,
    verify_release_manifest, VerificationFailureKind,
};

fn make_vcf_board() -> (RuleProfile, Board) {
    let prof = RuleProfile::from_id(RuleProfileId::Freestyle15);
    let mut board = Board::for_profile(&prof).unwrap();
    for &(r, c, col) in &[
        (7, 4, Color::White),
        (7, 5, Color::Black),
        (7, 6, Color::Black),
        (7, 7, Color::Black),
        (5, 8, Color::Black),
        (4, 8, Color::Black),
        (1, 1, Color::White),
        (2, 2, Color::White),
    ] {
        board.place_stone(Coord::new(r, c), col).unwrap();
    }
    (prof, board)
}

#[test]
fn verifier_accepts_real_vcf_vct_and_dfpn_proofs() {
    let (prof, mut board) = make_vcf_board();
    let vcf = solve_vcf("v-vcf", &mut board, &prof, "free", Color::Black, VcfLimits::default());
    let rep_vcf = verify_proof_certificate(&vcf);
    assert!(rep_vcf.passed, "VCF proof failed verification: {rep_vcf:?}");

    // VCT proof.
    let mut b2 = Board::for_profile(&prof).unwrap();
    for &(r, c, col) in &[
        (7, 5, Color::Black),
        (7, 6, Color::Black),
        (5, 5, Color::Black),
        (6, 6, Color::Black),
        (2, 2, Color::White),
        (12, 12, Color::White),
    ] {
        b2.place_stone(Coord::new(r, c), col).unwrap();
    }
    let vct = solve_vct("v-vct", &mut b2, &prof, "free", Color::Black, VctLimits::default());
    let rep_vct = verify_proof_certificate(&vct);
    assert!(rep_vct.passed, "VCT proof failed verification: {rep_vct:?}");

    // DFPN 5x5 proof.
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
    let dfpn = solve_dfpn(
        "v-dfpn",
        &mut b5,
        &p5,
        "free",
        Color::Black,
        DfpnLimits {
            max_nodes: 30_000,
            time_limit_ms: 2_000,
            max_ply: 8,
            exhaustive_legal_moves: true,
        },
    );
    let rep_dfpn = verify_proof_certificate(&dfpn);
    assert!(rep_dfpn.passed, "DFPN proof failed verification: {rep_dfpn:?}");
}

#[test]
fn verifier_rejects_altered_defense_false_terminal_wrong_opening_and_guessed_values() {
    let (prof, mut board) = make_vcf_board();
    let base = solve_vcf("neg-base", &mut board, &prof, "free", Color::Black, VcfLimits::default());

    // 1. Altered defense set.
    let mut altered = base.clone();
    if let Some(and_node) = altered
        .dag
        .nodes
        .iter_mut()
        .find(|n| n.node_kind == ProofNodeKind::AndNode)
    {
        and_node.children.clear();
    }
    altered = altered.finalize_hash();
    let r1 = verify_proof_certificate(&altered);
    assert!(!r1.passed);
    assert_eq!(
        r1.failure_kind,
        Some(VerificationFailureKind::IncompleteDefenseCoverage)
    );

    // 2. False terminal (convert root child into TerminalWin immediately).
    let mut false_term = base.clone();
    let root_id = false_term.dag.root_id;
    let first_child_id = false_term
        .dag
        .nodes
        .iter()
        .find(|n| n.id == root_id)
        .unwrap()
        .children[0]
        .child_id;
    let term = false_term
        .dag
        .nodes
        .iter_mut()
        .find(|n| n.id == first_child_id)
        .unwrap();
    term.node_kind = ProofNodeKind::TerminalWin;
    term.children.clear();
    term.reduction_lemma = ReductionLemma::TerminalFiveInARow;
    false_term = false_term.finalize_hash();
    let r2 = verify_proof_certificate(&false_term);
    assert!(!r2.passed);
    assert_eq!(r2.failure_kind, Some(VerificationFailureKind::FalseTerminal));

    // 3. Wrong opening.
    let mut wrong_open = base.clone();
    wrong_open.opening_phase = "swap2".to_string();
    wrong_open = wrong_open.finalize_hash();
    let r3 = verify_proof_certificate(&wrong_open);
    assert!(!r3.passed);
    assert_eq!(
        r3.failure_kind,
        Some(VerificationFailureKind::ProfileOrOpeningMismatch)
    );

    // 4. Guessed value (HeuristicCutoff inside ProvedWin).
    let mut guessed = base.clone();
    if let Some(n) = guessed.dag.nodes.iter_mut().find(|n| n.id == root_id) {
        n.reduction_lemma = ReductionLemma::HeuristicCutoff;
    }
    guessed = guessed.finalize_hash();
    let r4 = verify_proof_certificate(&guessed);
    assert!(!r4.passed);
    assert_eq!(
        r4.failure_kind,
        Some(VerificationFailureKind::GuessedOrUnprovedClaim)
    );
}

#[test]
fn differential_oracle_and_manifest_signer_verify_cleanly() {
    let diff = run_oracle_differential_check(1337, 9, 25);
    assert!(diff.all_passed, "differential mismatches: {:?}", diff.mismatches);
    assert!(diff.states_compared > 50);

    let dir = std::env::temp_dir().join(format!(
        "fivefold_manifest_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.json"), b"{\"ok\":true}").unwrap();
    std::fs::write(dir.join("b.txt"), b"sample payload").unwrap();

    let manifest = build_release_manifest(
        &dir,
        &[("a.json", "evidence"), ("b.txt", "notes")],
        "deadbeef",
        "v0.1.0-test",
    )
    .unwrap();
    let txt = format_sha256sums_txt(&manifest);
    assert!(txt.contains("a.json"));
    let ok = verify_release_manifest(&dir, &manifest);
    assert!(ok.all_verified);

    // Tampering a file must trigger hash_mismatches.
    std::fs::write(dir.join("a.json"), b"{\"ok\":false}").unwrap();
    let fail = verify_release_manifest(&dir, &manifest);
    assert!(!fail.all_verified);
    assert_eq!(fail.hash_mismatches.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);

    let corrupt = run_adversarial_corruption_suite();
    assert!(corrupt.all_rejected, "corrupt suite probes failed: {:?}", corrupt.probes);
    assert!(corrupt.total_probes >= 8);

    let corpus = audit_builtin_replay_corpus();
    assert!(corpus.all_passed, "corpus check failed: {:?}", corpus.results);
}
