use std::fs;
use std::path::Path;
use serde::{Deserialize, Serialize};

use fivefold_core::{
    analyze_quadrant_balance, builtin_opening_book, verify_all_renju_curriculum_cases,
    verify_d4_group_axioms, Board, Color, Coord, RuleProfile, RuleProfileId,
};
use fivefold_eval::{
    diagnose_training_samples, generate_mixed_profile_curriculum, CurriculumSchedule,
};
use fivefold_search::{
    resolve_tempo_race, run_search_kernel_microbenchmark, TempoRaceVerdict,
};
use fivefold_threat::{
    audit_proof_certificate_structure, audit_renju_proof_compliance, compress_and_narrate_proof,
    lint_proof_certificate_invariants, run_motif_proof_benchmark,
};
use fivefold_verify::{
    audit_builtin_replay_corpus, run_adversarial_corruption_suite, run_oracle_differential_check,
};

/// Comprehensive diagnostic audit report spanning every crate invariant without long slow runs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComprehensiveDiagnosticsReport {
    pub d4_axioms_valid: bool,
    pub quadrant_symmetry_check_ok: bool,
    pub opening_book_entries: usize,
    pub renju_curriculum_total: usize,
    pub renju_curriculum_passed: usize,
    pub motif_proof_total: usize,
    pub motif_proof_passed: usize,
    pub motif_lint_clean_count: usize,
    pub renju_compliance_passed: bool,
    pub differential_states_checked: usize,
    pub differential_passed: bool,
    pub corruption_probes_total: usize,
    pub corruption_probes_rejected: usize,
    pub replay_corpus_passed: usize,
    pub replay_corpus_total: usize,
    pub curriculum_samples_generated: usize,
    pub dead_board_feature_count: usize,
    pub search_benchmark_pvs_nps: u64,
    pub search_benchmark_agreed: usize,
    pub tempo_race_check_ok: bool,
    pub all_checks_passed: bool,
}

/// Runs fast deterministic diagnostics across `core`, `threat`, `eval`, `search`, and `verify`,
/// emitting both JSON and Markdown readiness reports into `out_dir`.
pub fn run_full_system_diagnostics(out_dir: &Path) -> Result<ComprehensiveDiagnosticsReport, String> {
    fs::create_dir_all(out_dir).map_err(|e| format!("create_dir_all failed: {e}"))?;

    let d4_axioms_valid = verify_d4_group_axioms(5);
    let mut b_sym = Board::for_profile(&RuleProfile::from_id(RuleProfileId::StandardSwap2))
        .map_err(|e| e.to_string())?;
    let _ = b_sym.place_stone(Coord::new(7, 7), Color::Black);
    let quad = analyze_quadrant_balance(&b_sym);
    let quadrant_symmetry_check_ok = quad.stabilizer_symmetries.len() == 8;
    let opening_book_entries = builtin_opening_book().len();

    let curr = verify_all_renju_curriculum_cases();
    let motif_results = run_motif_proof_benchmark();
    let motif_proof_total = motif_results.len();
    let mut motif_proof_passed = 0usize;
    let mut motif_lint_clean_count = 0usize;
    let mut renju_compliance_passed = true;

    for (_id, passed, cert) in &motif_results {
        if *passed {
            motif_proof_passed += 1;
        }
        let lint = lint_proof_certificate_invariants(cert);
        if lint.clean {
            motif_lint_clean_count += 1;
        }
        let audit = audit_proof_certificate_structure(cert);
        if !audit.sha256_valid {
            renju_compliance_passed = false;
        }
        let (_comp, _narr) = compress_and_narrate_proof(cert, 3);
        let renju_comp = audit_renju_proof_compliance(cert);
        if !renju_comp.passed {
            renju_compliance_passed = false;
        }
    }

    let diff = run_oracle_differential_check(2026_12_06, 12, 24);
    let corrupt = run_adversarial_corruption_suite();
    let corpus = audit_builtin_replay_corpus();

    let (c_train, _c_hold, _c_stats) = generate_mixed_profile_curriculum(&CurriculumSchedule {
        games_per_profile: 2,
        max_plies_per_game: 16,
        ..Default::default()
    });
    let diag = diagnose_training_samples(&c_train);

    let bench = run_search_kernel_microbenchmark();
    let p7 = RuleProfile::from_id(RuleProfileId::SmallFreestyle7);
    let mut b7 = Board::for_profile(&p7).map_err(|e| e.to_string())?;
    for &(r, c) in &[(3, 2), (3, 3), (3, 4)] {
        let _ = b7.place_stone(Coord::new(r, c), Color::Black);
    }
    let race = resolve_tempo_race(&mut b7, &p7, Color::Black);
    let tempo_race_check_ok = race.verdict == TempoRaceVerdict::MoverHoldsUnstoppableStraightFour;

    let all_checks_passed = d4_axioms_valid
        && quadrant_symmetry_check_ok
        && curr.passed_cases == curr.total_cases
        && motif_proof_passed == motif_proof_total
        && motif_lint_clean_count == motif_proof_total
        && renju_compliance_passed
        && diff.all_passed
        && corrupt.all_rejected
        && corpus.all_passed
        && tempo_race_check_ok;

    let report = ComprehensiveDiagnosticsReport {
        d4_axioms_valid,
        quadrant_symmetry_check_ok,
        opening_book_entries,
        renju_curriculum_total: curr.total_cases,
        renju_curriculum_passed: curr.passed_cases,
        motif_proof_total,
        motif_proof_passed,
        motif_lint_clean_count,
        renju_compliance_passed,
        differential_states_checked: diff.states_compared,
        differential_passed: diff.all_passed,
        corruption_probes_total: corrupt.total_probes,
        corruption_probes_rejected: corrupt.rejected_count,
        replay_corpus_passed: corpus.items_passed,
        replay_corpus_total: corpus.items_checked,
        curriculum_samples_generated: c_train.len(),
        dead_board_feature_count: diag.dead_board_features.len(),
        search_benchmark_pvs_nps: bench.mean_pvs_nps,
        search_benchmark_agreed: bench.top_move_agreement_count,
        tempo_race_check_ok,
        all_checks_passed,
    };

    let json_bytes = serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?;
    fs::write(out_dir.join("system_diagnostics.json"), json_bytes).map_err(|e| e.to_string())?;

    let mut md = String::new();
    md.push_str("# Fivefold System Diagnostics Report\n\n");
    md.push_str(&format!("- All Checks Passed: `{}`\n", report.all_checks_passed));
    md.push_str(&format!(
        "- D4 Group Axioms: `{}` (Quadrant Center Check: `{}`)\n",
        report.d4_axioms_valid, report.quadrant_symmetry_check_ok
    ));
    md.push_str(&format!(
        "- RIF Renju Curriculum: `{}/{}` passed\n",
        report.renju_curriculum_passed, report.renju_curriculum_total
    ));
    md.push_str(&format!(
        "- Motif Proofs & DAG Lint: `{}/{}` passed (`{}` clean DAGs)\n",
        report.motif_proof_passed, report.motif_proof_total, report.motif_lint_clean_count
    ));
    md.push_str(&format!(
        "- Differential Oracle Cross-Check: `{}` states compared (`passed={}`)\n",
        report.differential_states_checked, report.differential_passed
    ));
    md.push_str(&format!(
        "- Adversarial Corruption Probes: `{}/{}` rejected\n",
        report.corruption_probes_rejected, report.corruption_probes_total
    ));
    md.push_str(&format!(
        "- Multi-Format Replay Corpus: `{}/{}` round-trips verified\n",
        report.replay_corpus_passed, report.replay_corpus_total
    ));
    md.push_str(&format!(
        "- Search Microbenchmark: `{}` NPS mean across `{}` fixtures (`{}` top-move agreement)\n",
        report.search_benchmark_pvs_nps, bench.fixtures_evaluated, report.search_benchmark_agreed
    ));
    fs::write(out_dir.join("system_diagnostics.md"), md).map_err(|e| e.to_string())?;

    Ok(report)
}
