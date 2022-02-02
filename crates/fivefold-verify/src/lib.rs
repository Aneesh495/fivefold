pub mod bundle_verifier;
pub mod evidence_index;
pub mod manifest_signer;
pub mod negative_controls;
pub mod oracle_differential;
pub mod proof_checker;
pub mod record_corruptor;
pub mod replay_auditor;
pub mod replay_corpus_auditor;

pub use bundle_verifier::{
    sha256_bytes, sha256_file, verify_bundle_directory, AcceptanceManifest, ArenaSummary,
    AuditSummary, BundleVerificationReport, ManifestArtifact, ProfileArenaStats, ProofBatchSummary,
};
pub use evidence_index::{build_evidence_index, EvidenceEntry, EvidenceIndex, GateOutcome};
pub use manifest_signer::{
    build_release_manifest, format_sha256sums_txt, verify_release_manifest,
    ManifestVerificationResult, ReleaseChecksumManifest, SignedArtifactEntry,
};
pub use negative_controls::{
    run_semantic_negative_controls, NegativeControlCase, NegativeControlReport,
};
pub use oracle_differential::{
    run_oracle_differential_check, DifferentialMismatch, DifferentialReport,
};
pub use proof_checker::{verify_proof_certificate, ProofVerificationResult, VerificationFailureKind};
pub use record_corruptor::{
    run_adversarial_corruption_suite, CorruptionProbeResult, CorruptionSuiteReport,
};
pub use replay_auditor::{audit_replay_record, ReplayAuditReport};
pub use replay_corpus_auditor::{
    audit_builtin_replay_corpus, ReplayCorpusItemResult, ReplayCorpusReport,
};
