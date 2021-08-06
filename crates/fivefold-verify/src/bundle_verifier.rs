use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use fivefold_core::{validate_and_replay_record, FivefoldRecord};
use fivefold_eval::TrainingCampaignReport;
use fivefold_threat::ProofCertificate;

use crate::proof_checker::{verify_proof_certificate, ProofVerificationResult};

/// Entry in an acceptance bundle's `manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestArtifact {
    pub rel_path: String,
    pub sha256: String,
    pub size_bytes: u64,
}

/// Top-level acceptance manifest emitted by `fivefold-arena` and verified independently by
/// `fivefold-verify`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcceptanceManifest {
    pub schema_version: String,
    pub run_id: String,
    pub git_commit: String,
    pub profile_versions: Vec<String>,
    pub artifacts: Vec<ManifestArtifact>,
}

/// Rollup summary of scenario fixtures & frozen game states audited.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditSummary {
    pub scenarios_attempted: usize,
    pub scenarios_passed: usize,
    pub frozen_states_attempted: usize,
    pub frozen_states_passed: usize,
    pub fuzz_games_attempted: usize,
    pub fuzz_states_checked: usize,
    pub failures: Vec<String>,
}

/// Rollup summary of the 2,000+ side-swapped arena evaluation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArenaSummary {
    pub games_attempted: usize,
    pub games_completed: usize,
    pub illegal_moves_observed: usize,
    pub timeouts_observed: usize,
    pub per_profile: Vec<ProfileArenaStats>,
    pub failures: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileArenaStats {
    pub profile_slug: String,
    pub profile_version: String,
    pub games: usize,
    pub player_one_wins: usize,
    pub player_two_wins: usize,
    pub black_wins: usize,
    pub white_wins: usize,
    pub draws: usize,
    pub classical_wins: usize,
    pub learned_wins: usize,
    pub timeouts: usize,
    pub avg_plies: f64,
}

/// Rollup summary of proof checks generated in the bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProofBatchSummary {
    pub proofs_attempted: usize,
    pub proofs_passed: usize,
    pub certificate_files: Vec<String>,
}

/// Complete independent verification outcome for an acceptance bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleVerificationReport {
    pub passed: bool,
    pub run_id: String,
    pub failure_reasons: Vec<String>,
    pub failure_codes: Vec<String>,
    pub manifest_files_checked: usize,
    pub proofs_verified: usize,
    pub replays_verified: usize,
    pub proof_results: Vec<ProofVerificationResult>,
}

pub fn sha256_bytes(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_file(path: &Path) -> Result<(String, u64), String> {
    let bytes = fs::read(path).map_err(|e| format!("failed reading {}: {e}", path.display()))?;
    let len = bytes.len() as u64;
    Ok((sha256_bytes(&bytes), len))
}

/// Independently verifies an existing acceptance or proof bundle directory.
pub fn verify_bundle_directory(bundle_dir: &Path, require_full_gates: bool) -> BundleVerificationReport {
    let mut failure_reasons = Vec::new();
    let mut failure_codes = Vec::new();
    let mut record_err = |code: &str, msg: String| {
        if !failure_codes.iter().any(|c| c == code) {
            failure_codes.push(code.to_string());
        }
        failure_reasons.push(msg);
    };

    let manifest_path = bundle_dir.join("manifest.json");
    let manifest_bytes = match fs::read(&manifest_path) {
        Ok(b) => b,
        Err(e) => {
            record_err(
                "missing_manifest",
                format!("cannot read {}: {e}", manifest_path.display()),
            );
            return BundleVerificationReport {
                passed: false,
                run_id: String::new(),
                failure_reasons,
                failure_codes,
                manifest_files_checked: 0,
                proofs_verified: 0,
                replays_verified: 0,
                proof_results: Vec::new(),
            };
        }
    };

    let manifest: AcceptanceManifest = match serde_json::from_slice(&manifest_bytes) {
        Ok(m) => m,
        Err(e) => {
            record_err("corrupt_manifest", format!("invalid manifest JSON: {e}"));
            return BundleVerificationReport {
                passed: false,
                run_id: String::new(),
                failure_reasons,
                failure_codes,
                manifest_files_checked: 0,
                proofs_verified: 0,
                replays_verified: 0,
                proof_results: Vec::new(),
            };
        }
    };

    // 1. Verify every artifact listed in manifest.json exists and matches its SHA-256 & byte size.
    let mut artifact_map: HashMap<String, ManifestArtifact> = HashMap::new();
    let mut manifest_files_checked = 0usize;
    for art in &manifest.artifacts {
        artifact_map.insert(art.rel_path.clone(), art.clone());
        let full = bundle_dir.join(&art.rel_path);
        match sha256_file(&full) {
            Ok((actual_sha, actual_size)) => {
                manifest_files_checked += 1;
                if actual_sha != art.sha256 || actual_size != art.size_bytes {
                    record_err(
                        "artifact_hash_mismatch",
                        format!(
                            "artifact '{}' hash/size mismatch (expected {}/{}, actual {actual_sha}/{actual_size})",
                            art.rel_path, art.sha256, art.size_bytes
                        ),
                    );
                }
            }
            Err(e) => {
                record_err(
                    "missing_artifact",
                    format!("missing manifest artifact '{}': {e}", art.rel_path),
                );
            }
        }
    }

    // 2. Verify all proof certificates referenced by proof_summary.json (or inside proofs/).
    let mut proof_results = Vec::new();
    let mut proofs_verified = 0usize;
    let proof_summary_path = bundle_dir.join("proof_summary.json");
    if proof_summary_path.exists() {
        if !artifact_map.contains_key("proof_summary.json") {
            record_err(
                "unmanifested_file",
                "proof_summary.json is not listed in manifest.json".to_string(),
            );
        }
        match fs::read(&proof_summary_path)
            .ok()
            .and_then(|b| serde_json::from_slice::<ProofBatchSummary>(&b).ok())
        {
            Some(ps) => {
                if ps.proofs_attempted != ps.proofs_passed
                    || ps.certificate_files.len() != ps.proofs_attempted
                {
                    record_err(
                        "proof_batch_denominator_mismatch",
                        format!(
                            "proof_summary mismatch: attempted={}, passed={}, files={}",
                            ps.proofs_attempted,
                            ps.proofs_passed,
                            ps.certificate_files.len()
                        ),
                    );
                }
                if require_full_gates && ps.proofs_passed < 100 {
                    record_err(
                        "insufficient_proofs",
                        format!("expected >= 100 verified proofs, got {}", ps.proofs_passed),
                    );
                }
                for rel in &ps.certificate_files {
                    if !artifact_map.contains_key(rel) {
                        record_err(
                            "missing_manifest_entry",
                            format!("proof file '{rel}' omitted from manifest.json"),
                        );
                    }
                    let p = bundle_dir.join(rel);
                    match fs::read(&p)
                        .ok()
                        .and_then(|b| serde_json::from_slice::<ProofCertificate>(&b).ok())
                    {
                        Some(cert) => {
                            let vr = verify_proof_certificate(&cert);
                            if !vr.passed {
                                let code = vr
                                    .failure_kind
                                    .as_ref()
                                    .map(|k| format!("{k:?}"))
                                    .unwrap_or_else(|| "proof_failed".to_string());
                                record_err(&code, format!("proof '{rel}' rejected: {}", vr.detail));
                            } else {
                                proofs_verified += 1;
                            }
                            proof_results.push(vr);
                        }
                        None => {
                            record_err(
                                "corrupt_proof_certificate",
                                format!("failed parsing proof certificate '{rel}'"),
                            );
                        }
                    }
                }
            }
            None => {
                record_err(
                    "corrupt_proof_summary",
                    "failed parsing proof_summary.json".to_string(),
                );
            }
        }
    } else if require_full_gates {
        record_err("missing_proof_summary", "proof_summary.json missing".to_string());
    }

    // 3. Verify all recorded replays in `replays/` using strict validator.
    let mut replays_verified = 0usize;
    let replays_dir = bundle_dir.join("replays");
    if replays_dir.exists() {
        if let Ok(entries) = fs::read_dir(&replays_dir) {
            for ent in entries.flatten() {
                let p = ent.path();
                if p.extension().and_then(|e| e.to_str()) == Some("json") {
                    let rel = format!(
                        "replays/{}",
                        p.file_name().and_then(|n| n.to_str()).unwrap_or("")
                    );
                    if !artifact_map.contains_key(&rel) {
                        record_err(
                            "missing_manifest_entry",
                            format!("replay '{rel}' omitted from manifest.json"),
                        );
                    }
                    match fs::read(&p)
                        .ok()
                        .and_then(|b| serde_json::from_slice::<FivefoldRecord>(&b).ok())
                    {
                        Some(rec) => match validate_and_replay_record(&rec) {
                            Ok(_) => replays_verified += 1,
                            Err(e) => {
                                record_err(
                                    "broken_replay",
                                    format!("replay '{rel}' failed strict validation: {e}"),
                                );
                            }
                        },
                        None => {
                            record_err("corrupt_replay", format!("cannot parse replay '{rel}'"));
                        }
                    }
                }
            }
        }
    }

    // 4. Verify audit, arena, and training rollups when full gates are required.
    if require_full_gates {
        let audit_path = bundle_dir.join("audit_summary.json");
        match fs::read(&audit_path)
            .ok()
            .and_then(|b| serde_json::from_slice::<AuditSummary>(&b).ok())
        {
            Some(a) => {
                if a.scenarios_attempted < 500
                    || a.scenarios_passed != a.scenarios_attempted
                    || a.frozen_states_attempted < 5000
                    || a.frozen_states_passed != a.frozen_states_attempted
                    || !a.failures.is_empty()
                {
                    record_err(
                        "audit_gate_failed",
                        format!(
                            "audit rollup failed: scenarios {}/{}, frozen {}/{}, failures={}",
                            a.scenarios_passed,
                            a.scenarios_attempted,
                            a.frozen_states_passed,
                            a.frozen_states_attempted,
                            a.failures.len()
                        ),
                    );
                }
            }
            None => record_err("missing_audit_summary", "audit_summary.json missing or corrupt".to_string()),
        }

        let arena_path = bundle_dir.join("arena_summary.json");
        match fs::read(&arena_path)
            .ok()
            .and_then(|b| serde_json::from_slice::<ArenaSummary>(&b).ok())
        {
            Some(ar) => {
                let sum_games: usize = ar.per_profile.iter().map(|p| p.games).sum();
                let sum_outcomes: usize = ar
                    .per_profile
                    .iter()
                    .map(|p| p.black_wins + p.white_wins + p.draws)
                    .sum();
                let sum_seats: usize = ar
                    .per_profile
                    .iter()
                    .map(|p| p.player_one_wins + p.player_two_wins + p.draws)
                    .sum();
                if ar.games_attempted < 2000
                    || ar.games_completed != ar.games_attempted
                    || ar.illegal_moves_observed != 0
                    || !ar.failures.is_empty()
                    || sum_games != ar.games_completed
                    || sum_outcomes != ar.games_completed
                    || sum_seats != ar.games_completed
                {
                    record_err(
                        "arena_rollup_mismatch",
                        format!(
                            "arena rollup inconsistent: attempted={}, completed={}, sum_games={}, sum_outcomes={}, sum_seats={}, illegal={}, failures={}",
                            ar.games_attempted,
                            ar.games_completed,
                            sum_games,
                            sum_outcomes,
                            sum_seats,
                            ar.illegal_moves_observed,
                            ar.failures.len()
                        ),
                    );
                }
            }
            None => record_err("missing_arena_summary", "arena_summary.json missing or corrupt".to_string()),
        }

        let train_path = bundle_dir.join("training_report.json");
        match fs::read(&train_path)
            .ok()
            .and_then(|b| serde_json::from_slice::<TrainingCampaignReport>(&b).ok())
        {
            Some(tr) => {
                if !tr.leakage_check_passed || tr.seeds.len() < 3 || tr.per_seed_holdout.len() < 3 {
                    record_err(
                        "training_gate_failed",
                        "training report failed leakage or 3-seed check".to_string(),
                    );
                }
            }
            None => record_err("missing_training_report", "training_report.json missing or corrupt".to_string()),
        }
    }

    BundleVerificationReport {
        passed: failure_reasons.is_empty(),
        run_id: manifest.run_id,
        failure_reasons,
        failure_codes,
        manifest_files_checked,
        proofs_verified,
        replays_verified,
        proof_results,
    }
}
