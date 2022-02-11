use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use fivefold_core::{Action, Coord, FivefoldRecord};
use fivefold_threat::{ProofCertificate, ProofNodeKind, ProofStatus, ReductionLemma};

use crate::bundle_verifier::{
    sha256_file, verify_bundle_directory, AcceptanceManifest, ArenaSummary, ProofBatchSummary,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NegativeControlCase {
    pub control_id: String,
    pub description: String,
    pub expected_rejection_substring: String,
    pub verifier_rejected: bool,
    pub matched_expected_reason: bool,
    pub observed_codes: Vec<String>,
    pub observed_reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NegativeControlReport {
    pub total_controls: usize,
    pub passed_controls: usize,
    pub all_passed: bool,
    pub cases: Vec<NegativeControlCase>,
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("mkdir {}: {e}", dst.display()))?;
    let canonical_dst = fs::canonicalize(dst).ok();
    for ent in fs::read_dir(src).map_err(|e| format!("readdir {}: {e}", src.display()))? {
        let ent = ent.map_err(|e| e.to_string())?;
        let file_name = ent.file_name();
        if file_name == "_neg_controls_tmp" {
            continue;
        }
        let ty = ent.file_type().map_err(|e| e.to_string())?;
        let s = ent.path();
        if let (Ok(cs), Some(cd)) = (fs::canonicalize(&s), &canonical_dst) {
            if cd.starts_with(&cs) {
                continue;
            }
        }
        let d = dst.join(&file_name);
        if ty.is_dir() {
            copy_dir_recursive(&s, &d)?;
        } else {
            fs::copy(&s, &d).map_err(|e| format!("copy {} -> {}: {e}", s.display(), d.display()))?;
        }
    }
    Ok(())
}

/// Recomputes ordinary `manifest.json` hashes after mutating payload files so that semantic
/// negative controls prove the verifier detects domain lies even when manifest hashes match!
fn recompute_manifest_hashes(bundle_dir: &Path) -> Result<(), String> {
    let manifest_path = bundle_dir.join("manifest.json");
    let raw = fs::read(&manifest_path).map_err(|e| e.to_string())?;
    let mut manifest: AcceptanceManifest = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    for art in &mut manifest.artifacts {
        let p = bundle_dir.join(&art.rel_path);
        if p.exists() {
            let (sha, size) = sha256_file(&p)?;
            art.sha256 = sha;
            art.size_bytes = size;
        }
    }
    let out = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    fs::write(&manifest_path, out).map_err(|e| e.to_string())
}

/// Executes 6 semantic negative controls against copies of `valid_bundle_dir`:
/// 1. Altered defense set (omits a forced defense edge from an AND node)
/// 2. False terminal claim (marks a heuristic/non-winning node as TerminalWin)
/// 3. Wrong profile/opening mismatch (swaps profile_slug to incompatible ruleset)
/// 4. Broken replay transition (appends move after terminal win)
/// 5. Rollup/denominator mismatch (underreports games_completed vs per_profile sums)
/// 6. Missing/corrupted entry (deletes a manifested certificate without updating manifest)
pub fn run_semantic_negative_controls(
    valid_bundle_dir: &Path,
    work_dir: &Path,
    require_full_gates: bool,
) -> Result<NegativeControlReport, String> {
    if work_dir.exists() {
        let _ = fs::remove_dir_all(work_dir);
    }
    fs::create_dir_all(work_dir).map_err(|e| e.to_string())?;

    let mut cases = Vec::new();

    // Locate first proof file with a reachable AndNode from root_id (for altered defense control).
    let ps_raw = fs::read(valid_bundle_dir.join("proof_summary.json")).map_err(|e| e.to_string())?;
    let ps: ProofBatchSummary = serde_json::from_slice(&ps_raw).map_err(|e| e.to_string())?;
    let mut and_proof_rel: Option<String> = None;
    let mut any_proof_rel: Option<String> = None;
    for rel in &ps.certificate_files {
        if any_proof_rel.is_none() {
            any_proof_rel = Some(rel.clone());
        }
        let cert: ProofCertificate = serde_json::from_slice(
            &fs::read(valid_bundle_dir.join(rel)).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        if find_reachable_and_node_id(&cert).is_some() {
            and_proof_rel = Some(rel.clone());
            break;
        }
    }

    // Control 1: Altered defense set (with recomputed cert + manifest hashes).
    if let Some(rel) = and_proof_rel.or_else(|| any_proof_rel.clone()) {
        let dir = work_dir.join("nc1_altered_defense");
        copy_dir_recursive(valid_bundle_dir, &dir)?;
        let cert_path = dir.join(&rel);
        let mut cert: ProofCertificate =
            serde_json::from_slice(&fs::read(&cert_path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        if let Some(target_and_id) = find_reachable_and_node_id(&cert) {
            if let Some(and_node) = cert.dag.nodes.iter_mut().find(|n| n.id == target_and_id) {
                and_node.children.remove(0);
            }
        } else if let Some(or_node) = cert.dag.nodes.iter_mut().find(|n| n.id == cert.dag.root_id) {
            or_node.children.clear();
        }
        cert = cert.finalize_hash();
        fs::write(&cert_path, serde_json::to_vec_pretty(&cert).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        recompute_manifest_hashes(&dir)?;

        let rep = verify_bundle_directory(&dir, require_full_gates);
        let matched = !rep.passed
            && rep.failure_codes.iter().any(|c| {
                c.contains("IncompleteDefenseCoverage") || c.contains("BrokenTransition")
            });
        cases.push(NegativeControlCase {
            control_id: "nc1_altered_defense_set".to_string(),
            description: "Removed defense edge from AND node and recomputed cert + manifest SHA-256".to_string(),
            expected_rejection_substring: "IncompleteDefenseCoverage".to_string(),
            verifier_rejected: !rep.passed,
            matched_expected_reason: matched,
            observed_codes: rep.failure_codes,
            observed_reasons: rep.failure_reasons,
        });
    }

    // Control 2: False terminal claim (with recomputed cert + manifest hashes).
    if let Some(rel) = any_proof_rel.clone() {
        let dir = work_dir.join("nc2_false_terminal");
        copy_dir_recursive(valid_bundle_dir, &dir)?;
        let cert_path = dir.join(&rel);
        let mut cert: ProofCertificate =
            serde_json::from_slice(&fs::read(&cert_path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        // Convert the root OR node's child into a bogus TerminalWin immediately after 1 move
        // on a board with no 5-in-a-row / double-four!
        let root_id = cert.dag.root_id;
        let reachable_non_term = find_reachable_non_terminal_child_id(&cert);
        if let Some(target_id) = reachable_non_term {
            if let Some(term) = cert.dag.nodes.iter_mut().find(|n| n.id == target_id) {
                term.node_kind = ProofNodeKind::TerminalWin;
                term.children.clear();
                term.reduction_lemma = ReductionLemma::TerminalFiveInARow;
            }
        } else if let Some(root) = cert.dag.nodes.iter_mut().find(|n| n.id == root_id) {
            root.reduction_lemma = ReductionLemma::HeuristicCutoff;
        }
        cert = cert.finalize_hash();
        fs::write(&cert_path, serde_json::to_vec_pretty(&cert).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        recompute_manifest_hashes(&dir)?;

        let rep = verify_bundle_directory(&dir, require_full_gates);
        let matched = !rep.passed
            && rep.failure_codes.iter().any(|c| {
                c.contains("FalseTerminal")
                    || c.contains("GuessedOrUnprovedClaim")
                    || c.contains("DefenderCounterwinMissed")
            });
        cases.push(NegativeControlCase {
            control_id: "nc2_false_terminal_claim".to_string(),
            description: "Mutated non-terminal node to TerminalWin and recomputed cert + manifest hashes".to_string(),
            expected_rejection_substring: "FalseTerminal".to_string(),
            verifier_rejected: !rep.passed,
            matched_expected_reason: matched,
            observed_codes: rep.failure_codes,
            observed_reasons: rep.failure_reasons,
        });
    }

    // Control 3: Wrong opening / rule profile mismatch (with recomputed hashes).
    if let Some(rel) = any_proof_rel.clone() {
        let dir = work_dir.join("nc3_wrong_profile_opening");
        copy_dir_recursive(valid_bundle_dir, &dir)?;
        let cert_path = dir.join(&rel);
        let mut cert: ProofCertificate =
            serde_json::from_slice(&fs::read(&cert_path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        cert.opening_phase = "swap2".to_string();
        if cert.profile_slug == "standard-swap2" {
            cert.opening_phase = "soosyrv8".to_string();
        }
        cert = cert.finalize_hash();
        fs::write(&cert_path, serde_json::to_vec_pretty(&cert).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        recompute_manifest_hashes(&dir)?;

        let rep = verify_bundle_directory(&dir, require_full_gates);
        let matched = !rep.passed
            && rep
                .failure_codes
                .iter()
                .any(|c| c.contains("ProfileOrOpeningMismatch"));
        cases.push(NegativeControlCase {
            control_id: "nc3_wrong_opening_profile".to_string(),
            description: "Injected mismatched opening_phase vs profile_slug with valid SHA-256".to_string(),
            expected_rejection_substring: "ProfileOrOpeningMismatch".to_string(),
            verifier_rejected: !rep.passed,
            matched_expected_reason: matched,
            observed_codes: rep.failure_codes,
            observed_reasons: rep.failure_reasons,
        });
    }

    // Control 4: Broken replay transition (terminal continuation after win, hashes recomputed).
    let replays_dir = valid_bundle_dir.join("replays");
    if replays_dir.exists() {
        if let Some(first_replay) = fs::read_dir(&replays_dir)
            .ok()
            .and_then(|mut it| it.find_map(|e| e.ok()))
        {
            let dir = work_dir.join("nc4_broken_replay");
            copy_dir_recursive(valid_bundle_dir, &dir)?;
            let target = dir.join("replays").join(first_replay.file_name());
            let mut rec: FivefoldRecord =
                serde_json::from_slice(&fs::read(&target).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            // Play on an already-occupied center square (7,7) to force an illegal transition!
            rec.actions.push(Action::PlaceStone {
                coord: Coord::new(7, 7),
            });
            fs::write(&target, serde_json::to_vec_pretty(&rec).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
            recompute_manifest_hashes(&dir)?;

            let rep = verify_bundle_directory(&dir, require_full_gates);
            let matched = !rep.passed
                && rep.failure_codes.iter().any(|c| c.contains("broken_replay"));
            cases.push(NegativeControlCase {
                control_id: "nc4_broken_replay_transition".to_string(),
                description: "Appended illegal/terminal-continuation move to replay and updated manifest".to_string(),
                expected_rejection_substring: "broken_replay".to_string(),
                verifier_rejected: !rep.passed,
                matched_expected_reason: matched,
                observed_codes: rep.failure_codes,
                observed_reasons: rep.failure_reasons,
            });
        }
    }

    // Control 5: Rollup / denominator tampering (when arena_summary.json exists).
    let arena_src = valid_bundle_dir.join("arena_summary.json");
    if arena_src.exists() && require_full_gates {
        let dir = work_dir.join("nc5_rollup_tamper");
        copy_dir_recursive(valid_bundle_dir, &dir)?;
        let target = dir.join("arena_summary.json");
        let mut ar: ArenaSummary =
            serde_json::from_slice(&fs::read(&target).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        ar.games_completed = ar.games_completed.saturating_sub(17);
        fs::write(&target, serde_json::to_vec_pretty(&ar).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        recompute_manifest_hashes(&dir)?;

        let rep = verify_bundle_directory(&dir, require_full_gates);
        let matched = !rep.passed
            && rep
                .failure_codes
                .iter()
                .any(|c| c.contains("arena_rollup_mismatch"));
        cases.push(NegativeControlCase {
            control_id: "nc5_rollup_denominator_tamper".to_string(),
            description: "Modified arena_summary completed count without matching per-profile sums".to_string(),
            expected_rejection_substring: "arena_rollup_mismatch".to_string(),
            verifier_rejected: !rep.passed,
            matched_expected_reason: matched,
            observed_codes: rep.failure_codes,
            observed_reasons: rep.failure_reasons,
        });
    }

    // Control 6: Missing/corrupted manifest artifact (deleted without manifest update).
    if let Some(rel) = any_proof_rel {
        let dir = work_dir.join("nc6_missing_artifact");
        copy_dir_recursive(valid_bundle_dir, &dir)?;
        let _ = fs::remove_file(dir.join(&rel));
        let rep = verify_bundle_directory(&dir, require_full_gates);
        let matched = !rep.passed
            && rep
                .failure_codes
                .iter()
                .any(|c| c.contains("missing_artifact"));
        cases.push(NegativeControlCase {
            control_id: "nc6_missing_manifest_artifact".to_string(),
            description: "Deleted manifested proof certificate without updating manifest.json".to_string(),
            expected_rejection_substring: "missing_artifact".to_string(),
            verifier_rejected: !rep.passed,
            matched_expected_reason: matched,
            observed_codes: rep.failure_codes,
            observed_reasons: rep.failure_reasons,
        });
    }

    // Also include a guessed-value control (Status=ProvedWin with HeuristicCutoff lemma) to guarantee >=4 semantic controls even for proof-only bundles!
    if let Some(rel) = ps.certificate_files.first() {
        let dir = work_dir.join("nc_guessed_value");
        copy_dir_recursive(valid_bundle_dir, &dir)?;
        let cert_path = dir.join(rel);
        let mut cert: ProofCertificate =
            serde_json::from_slice(&fs::read(&cert_path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        cert.status = ProofStatus::ProvedWin {
            winner: cert.attacker,
            depth_bound: 1,
            winning_move: None,
        };
        if let Some(n) = cert.dag.nodes.first_mut() {
            n.reduction_lemma = ReductionLemma::HeuristicCutoff;
        }
        cert = cert.finalize_hash();
        fs::write(&cert_path, serde_json::to_vec_pretty(&cert).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        recompute_manifest_hashes(&dir)?;

        let rep = verify_bundle_directory(&dir, require_full_gates);
        let matched = !rep.passed
            && rep
                .failure_codes
                .iter()
                .any(|c| c.contains("GuessedOrUnprovedClaim"));
        cases.push(NegativeControlCase {
            control_id: "nc_guessed_value_claim".to_string(),
            description: "Marked HeuristicCutoff node as ProvedWin with recomputed SHA-256".to_string(),
            expected_rejection_substring: "GuessedOrUnprovedClaim".to_string(),
            verifier_rejected: !rep.passed,
            matched_expected_reason: matched,
            observed_codes: rep.failure_codes,
            observed_reasons: rep.failure_reasons,
        });
    }

    let passed_controls = cases
        .iter()
        .filter(|c| c.verifier_rejected && c.matched_expected_reason)
        .count();
    let total_controls = cases.len();
    Ok(NegativeControlReport {
        total_controls,
        passed_controls,
        all_passed: total_controls >= 4 && passed_controls == total_controls,
        cases,
    })
}

fn find_reachable_and_node_id(cert: &ProofCertificate) -> Option<u32> {
    let mut stack = vec![cert.dag.root_id];
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if let Some(node) = cert.dag.nodes.iter().find(|n| n.id == id) {
            if node.node_kind == ProofNodeKind::AndNode && !node.children.is_empty() {
                return Some(id);
            }
            for e in &node.children {
                stack.push(e.child_id);
            }
        }
    }
    None
}

fn find_reachable_non_terminal_child_id(cert: &ProofCertificate) -> Option<u32> {
    let mut stack = vec![cert.dag.root_id];
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if let Some(node) = cert.dag.nodes.iter().find(|n| n.id == id) {
            if id != cert.dag.root_id && node.node_kind != ProofNodeKind::TerminalWin {
                return Some(id);
            }
            for e in &node.children {
                stack.push(e.child_id);
            }
        }
    }
    None
}
