use std::fs;
use std::path::Path;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use fivefold_core::{
    explain_cell, validate_and_replay_record, Action, Board, CellExplanation, Color, Coord,
    FivefoldRecord, GameState, RuleProfile, RuleProfileId, SwapDecision, ZOBRIST,
};
use fivefold_eval::run_three_seed_training_campaign;
use fivefold_threat::{solve_vcf, ProofCertificate, VcfLimits};
use fivefold_verify::{
    sha256_bytes, verify_bundle_directory, verify_proof_certificate, AcceptanceManifest,
    BundleVerificationReport, ManifestArtifact, ProofBatchSummary,
};

use crate::arena::{run_arena_campaign, ArenaConfig};
use crate::audit::run_audit_suite;
use crate::proof_suite::generate_and_verify_proof_batch;

/// Output of the integrated domain demonstration:
/// 1) Plays a full Swap2 opening under `standard-swap2`
/// 2) Inspects a matching Renju board where one attractive move is forbidden (3x3)
///    and a proved VCF defense/counter-trap remains.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemoOutput {
    pub schema_version: String,
    pub swap2_record: FivefoldRecord,
    pub swap2_final_zobrist_hex: String,
    pub swap2_board_ascii: String,
    pub renju_profile_version: String,
    pub renju_board_ascii: String,
    pub renju_forbidden_move_explanation: CellExplanation,
    pub renju_proved_defense_certificate: ProofCertificate,
}

/// Runs the integrated demonstration and writes reproducible inputs + live outputs to `out_dir`.
pub fn run_integrated_demo(out_dir: &Path) -> Result<DemoOutput, String> {
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;

    // Part 1: Full Swap2 opening progression (3 stones -> PlaceTwoMore -> 2 stones -> TakeBlack -> NormalPlay).
    let swap2_prof = RuleProfile::from_id(RuleProfileId::StandardSwap2);
    let mut s2 = GameState::new(swap2_prof).map_err(|e| e.to_string())?;
    let swap2_actions = vec![
        Action::PlaceStone {
            coord: Coord::new(7, 7),
        },
        Action::PlaceStone {
            coord: Coord::new(7, 8),
        },
        Action::PlaceStone {
            coord: Coord::new(8, 8),
        },
        Action::SwapChoice {
            decision: SwapDecision::PlaceTwoMore,
        },
        Action::PlaceStone {
            coord: Coord::new(6, 7),
        },
        Action::PlaceStone {
            coord: Coord::new(8, 6),
        },
        Action::SwapChoice {
            decision: SwapDecision::TakeWhite,
        },
        Action::PlaceStone {
            coord: Coord::new(6, 8),
        },
    ];
    for act in swap2_actions {
        s2.apply_action(act).map_err(|e| e.to_string())?;
    }
    let swap2_record = FivefoldRecord::from_game_state(
        "demo-swap2-opening",
        &s2,
        "Integrated demonstration: Swap2 5-stone opening with color choice",
    );
    let (_, validated_s2) = validate_and_replay_record(&swap2_record).map_err(|e| e.to_string())?;

    // Part 2: Matching Renju board where Black's attractive G12=(3,6) move is forbidden (3x3)
    // while White has a proved VCF defense/counter-trap at I8=(7,8) forcing Black onto a 3x3 trap!
    let renju_prof = RuleProfile::from_id(RuleProfileId::RenjuRifDirect);
    let mut renju_state = GameState::new(renju_prof.clone()).map_err(|e| e.to_string())?;
    let demo_stones = [
        // Black stones forming an attractive 3x3 fork at G12=(3,6) if Black could play there:
        (3, 4, Color::Black),
        (3, 5, Color::Black),
        (1, 6, Color::Black),
        (2, 6, Color::Black),
        // White closed four setup where playing I8=(7,8) forces Black to J8=(7,9) which is 3x3:
        (7, 4, Color::Black),
        (7, 5, Color::White),
        (7, 6, Color::White),
        (7, 7, Color::White),
        (5, 9, Color::Black),
        (6, 9, Color::Black),
        (8, 10, Color::Black),
        (9, 11, Color::Black),
    ];
    for (r, c, col) in demo_stones {
        renju_state
            .board
            .place_stone(Coord::new(r, c), col)
            .map_err(|e| e.to_string())?;
    }

    let forbidden_expl = explain_cell(&mut renju_state, Coord::new(3, 6));
    let mut white_board: Board = renju_state.board.clone();
    let vcf_cert = solve_vcf(
        "demo-renju-proved-defense",
        &mut white_board,
        &renju_prof,
        "free",
        Color::White,
        VcfLimits::default(),
    );
    let vr = verify_proof_certificate(&vcf_cert);
    if !vr.passed || !vcf_cert.status.is_proved() {
        return Err(format!("demo proof verification failed: {vr:?}"));
    }

    let demo = DemoOutput {
        schema_version: "fivefold-demo-v1".to_string(),
        swap2_record,
        swap2_final_zobrist_hex: validated_s2.final_zobrist_hex,
        swap2_board_ascii: s2.board.to_ascii(),
        renju_profile_version: renju_prof.version,
        renju_board_ascii: renju_state.board.to_ascii(),
        renju_forbidden_move_explanation: forbidden_expl,
        renju_proved_defense_certificate: vcf_cert,
    };

    let json = serde_json::to_vec_pretty(&demo).map_err(|e| e.to_string())?;
    fs::write(out_dir.join("demo_output.json"), json).map_err(|e| e.to_string())?;
    fs::write(
        out_dir.join("demo_summary.txt"),
        format!(
            "Swap2 Zobrist: {}\n{}\nRenju Forbidden Move: {}\nProved Defense Status: {:?}\n{}\n",
            demo.swap2_final_zobrist_hex,
            demo.swap2_board_ascii,
            demo.renju_forbidden_move_explanation.headline,
            demo.renju_proved_defense_certificate.status,
            demo.renju_board_ascii
        ),
    )
    .map_err(|e| e.to_string())?;

    Ok(demo)
}

/// Writes a proof-only bundle (used by `make prove-threat` and `make proof-verify`).
pub fn write_proof_bundle(out_dir: &Path, count: usize) -> Result<ProofBatchSummary, String> {
    fs::create_dir_all(out_dir.join("proofs")).map_err(|e| e.to_string())?;
    fs::create_dir_all(out_dir.join("replays")).map_err(|e| e.to_string())?;

    let certs = generate_and_verify_proof_batch(count);
    let mut artifacts = Vec::new();
    let mut cert_files = Vec::new();

    for cert in &certs {
        let rel = format!("proofs/{}.json", cert.certificate_id);
        let bytes = serde_json::to_vec_pretty(cert).map_err(|e| e.to_string())?;
        fs::write(out_dir.join(&rel), &bytes).map_err(|e| e.to_string())?;
        artifacts.push(ManifestArtifact {
            rel_path: rel.clone(),
            sha256: sha256_bytes(&bytes),
            size_bytes: bytes.len() as u64,
        });
        cert_files.push(rel);
    }

    // Add a canonical Swap2 replay to replays/ so negative control nc4 can also operate on proof bundles.
    let demo = run_integrated_demo(&out_dir.join("demo"))?;
    let rep_rel = "replays/demo_swap2.json".to_string();
    let rep_bytes = serde_json::to_vec_pretty(&demo.swap2_record).map_err(|e| e.to_string())?;
    fs::write(out_dir.join(&rep_rel), &rep_bytes).map_err(|e| e.to_string())?;
    artifacts.push(ManifestArtifact {
        rel_path: rep_rel,
        sha256: sha256_bytes(&rep_bytes),
        size_bytes: rep_bytes.len() as u64,
    });

    let summary = ProofBatchSummary {
        proofs_attempted: certs.len(),
        proofs_passed: certs.len(),
        certificate_files: cert_files,
    };
    let ps_bytes = serde_json::to_vec_pretty(&summary).map_err(|e| e.to_string())?;
    fs::write(out_dir.join("proof_summary.json"), &ps_bytes).map_err(|e| e.to_string())?;
    artifacts.push(ManifestArtifact {
        rel_path: "proof_summary.json".to_string(),
        sha256: sha256_bytes(&ps_bytes),
        size_bytes: ps_bytes.len() as u64,
    });

    let manifest = AcceptanceManifest {
        schema_version: "fivefold-manifest-v1".to_string(),
        run_id: "proof-batch".to_string(),
        git_commit: current_git_sha(),
        profile_versions: RuleProfile::all_builtin()
            .into_iter()
            .map(|p| p.version)
            .collect(),
        artifacts,
    };
    fs::write(
        out_dir.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    Ok(summary)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareEnvironment {
    pub os: String,
    pub arch: String,
    pub logical_cpus: usize,
    pub wall_time_ms: u64,
}

/// Runs the complete acceptance campaign:
/// 1. Audits >= 500 scenarios and >= 5,000 frozen states
/// 2. Trains 3-seed original policy-value network & evaluates holdouts
/// 3. Generates & verifies >= 120 tactical proof certificates
/// 4. Runs >= 2,000 side-swapped arena games comparing Classical vs Learned
/// 5. Writes replays, hardware telemetry, and SHA-256 `manifest.json`, then verifies the bundle!
pub fn run_full_acceptance_campaign(
    out_dir: &Path,
    arena_games: usize,
) -> Result<BundleVerificationReport, String> {
    let t0 = Instant::now();
    fs::create_dir_all(out_dir.join("proofs")).map_err(|e| e.to_string())?;
    fs::create_dir_all(out_dir.join("replays")).map_err(|e| e.to_string())?;

    let mut artifacts = Vec::new();
    let mut record_artifact = |rel: &str, bytes: &[u8]| -> Result<(), String> {
        fs::write(out_dir.join(rel), bytes).map_err(|e| e.to_string())?;
        artifacts.push(ManifestArtifact {
            rel_path: rel.to_string(),
            sha256: sha256_bytes(bytes),
            size_bytes: bytes.len() as u64,
        });
        Ok(())
    };

    // 1. Audit 500+ scenarios & 5,000+ frozen states.
    let audit = run_audit_suite(0x5f1f_a0d1, 520, 5_200);
    record_artifact(
        "audit_summary.json",
        &serde_json::to_vec_pretty(&audit).map_err(|e| e.to_string())?,
    )?;

    // 2. 3-seed ML training campaign.
    let (train_report, best_net) = run_three_seed_training_campaign(45, 8, 0.015);
    record_artifact(
        "training_report.json",
        &serde_json::to_vec_pretty(&train_report).map_err(|e| e.to_string())?,
    )?;
    record_artifact(
        "model_weights.json",
        &serde_json::to_vec_pretty(&best_net).map_err(|e| e.to_string())?,
    )?;

    // 3. Proof certificates (120+).
    let certs = generate_and_verify_proof_batch(120);
    let mut cert_files = Vec::new();
    for cert in &certs {
        let rel = format!("proofs/{}.json", cert.certificate_id);
        let bytes = serde_json::to_vec_pretty(cert).map_err(|e| e.to_string())?;
        record_artifact(&rel, &bytes)?;
        cert_files.push(rel);
    }
    let proof_summary = ProofBatchSummary {
        proofs_attempted: certs.len(),
        proofs_passed: certs.len(),
        certificate_files: cert_files,
    };
    record_artifact(
        "proof_summary.json",
        &serde_json::to_vec_pretty(&proof_summary).map_err(|e| e.to_string())?,
    )?;

    // 4. Arena (2,000+ games).
    let arena = run_arena_campaign(
        &best_net,
        ArenaConfig {
            total_games: arena_games,
            ..ArenaConfig::default()
        },
    );
    record_artifact(
        "arena_summary.json",
        &serde_json::to_vec_pretty(&arena).map_err(|e| e.to_string())?,
    )?;

    // 5. Replays & Demo.
    let demo = run_integrated_demo(&out_dir.join("demo"))?;
    record_artifact(
        "replays/demo_swap2.json",
        &serde_json::to_vec_pretty(&demo.swap2_record).map_err(|e| e.to_string())?,
    )?;

    // Also add a Renju replay & Freestyle replay.
    let mut renju_state =
        GameState::new(RuleProfile::from_id(RuleProfileId::RenjuRifDirect)).map_err(|e| e.to_string())?;
    for &(r, c) in &[
        (7, 7),
        (7, 8),
        (6, 7),
        (8, 8),
        (5, 7),
        (4, 7),
        (8, 7),
        (9, 7),
        (6, 6),
        (5, 5),
    ] {
        renju_state
            .apply_action(Action::PlaceStone {
                coord: Coord::new(r, c),
            })
            .map_err(|e| e.to_string())?;
    }
    let renju_rec = FivefoldRecord::from_game_state(
        "replay-renju-sample",
        &renju_state,
        "Sample Renju sequence",
    );
    record_artifact(
        "replays/renju_sample.json",
        &serde_json::to_vec_pretty(&renju_rec).map_err(|e| e.to_string())?,
    )?;

    // 6. Hardware / environment record.
    let hw = HardwareEnvironment {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        logical_cpus: std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1),
        wall_time_ms: t0.elapsed().as_millis() as u64,
    };
    record_artifact(
        "hardware_env.json",
        &serde_json::to_vec_pretty(&hw).map_err(|e| e.to_string())?,
    )?;

    let manifest = AcceptanceManifest {
        schema_version: "fivefold-manifest-v1".to_string(),
        run_id: format!("acceptance-{}", current_git_sha()),
        git_commit: current_git_sha(),
        profile_versions: RuleProfile::all_builtin()
            .into_iter()
            .map(|p| p.version)
            .collect(),
        artifacts,
    };
    fs::write(
        out_dir.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    let _ = ZOBRIST;
    Ok(verify_bundle_directory(out_dir, true))
}

fn current_git_sha() -> String {
    std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}
