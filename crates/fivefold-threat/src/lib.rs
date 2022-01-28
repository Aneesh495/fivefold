pub mod certificate;
pub mod counterexample;
pub mod dag_canonicalizer;
pub mod dbs;
pub mod dfpn;
pub mod pattern_proofs;
pub mod pns;
pub mod proof_audit_log;
pub mod proof_checker_rules;
pub mod proof_compression;
pub mod proof_serializer;
pub mod renju_vcf_verifier;
pub mod swap_trap_detector;
pub mod threat;
pub mod threat_algebra;
pub mod threat_chain_explainer;
pub mod threat_heatmap;
pub mod threat_space_graph;
pub mod threat_tree_search;
pub mod vcf;
pub mod vcf_defense_proof;
pub mod vct;

pub use certificate::{
    ProofCertificate, ProofDag, ProofDagNode, ProofEdge, ProofNodeKind, ProofStatus, RootStone,
    SearchKind, UnresolvedReason,
};
pub use counterexample::{evaluate_counterexample_suite, RuleCounterexampleCase};
pub use dag_canonicalizer::{
    canonicalize_proof_certificate, render_clustered_proof_dot, CanonicalDagStats,
};
pub use dbs::{explore_dependency_forest, DependencyForestReport, DependencyNode};
pub use dfpn::{solve_dfpn, DfpnLimits};
pub use pattern_proofs::{
    builtin_tactical_motif_templates, run_motif_proof_benchmark, summarize_position_tactics,
    TacticalMotifTemplate,
};
pub use pns::{compute_conspiracy_bounds, solve_pns, ConspiracySummary, PnsLimits};
pub use proof_audit_log::{audit_proof_certificate_structure, LemmaAuditCount, ProofAuditReport};
pub use proof_checker_rules::{
    lint_proof_certificate_invariants, ProofLintIssue, ProofLintReport,
};
pub use proof_compression::{compress_and_narrate_proof, ProofNarrationReport};
pub use proof_serializer::{
    analyze_defensive_refutations, compact_proof_dag, extract_proof_variations,
    DefenseRefutationEntry, ProofVariationLine,
};
pub use renju_vcf_verifier::{
    audit_renju_proof_compliance, find_white_foul_trap_counters, prove_and_verify_renju_black_vcf,
    RenjuProofComplianceReport,
};
pub use swap_trap_detector::{inspect_opening_traps, OpeningTrapReport};
pub use threat::{
    analyze_threats, classify_threat_move, compute_forced_replies_after_threat, is_legal_stone,
    ForcedReplySet, OverlappingDefense, ReductionLemma, ThreatAnalysis, ThreatCategory,
    ThreatDependency, ThreatInstance,
};
pub use threat_algebra::{
    analyze_defense_cover, build_threat_interaction_matrix, export_proof_dag_dot,
    DefenseCoverAnalysis, ThreatPairRelation,
};
pub use threat_chain_explainer::{
    explain_tactical_chains, ExplainedThreatLink, TacticalChainReport,
};
pub use threat_heatmap::{compute_threat_heatmap, ThreatHeatCell, ThreatHeatmapReport};
pub use threat_space_graph::{build_threat_space_graph, ThreatSpaceEdge, ThreatSpaceGraph};
pub use threat_tree_search::{
    solve_threat_tree, DependencyStepTrace, ThreatTreeLimits, ThreatTreeOutcome,
};
pub use vcf::{solve_vcf, VcfLimits};
pub use vcf_defense_proof::{
    verify_defensive_candidates_against_vcf, DefenseSuiteReport, DefenseSurvivalResult,
};
pub use vct::{solve_vct, VctLimits};
