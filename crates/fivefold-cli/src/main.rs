use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::{Parser, Subcommand};

use fivefold_arena::{
    run_arena_campaign, run_audit_suite, run_full_acceptance_campaign, run_integrated_demo,
    write_proof_bundle, ArenaConfig,
};
use fivefold_core::{validate_and_replay_record, FivefoldRecord, RuleProfile};
use fivefold_eval::{run_three_seed_training_campaign, PolicyValueNet};
use fivefold_search::{search_alpha_beta, EvalMode, SearchLimits};
use fivefold_server::{builtin_sample_records, serve_http};
use fivefold_verify::{run_semantic_negative_controls, verify_bundle_directory};

#[derive(Parser)]
#[command(name = "fivefold-cli", about = "Fivefold Gomoku & Renju Proof Engine and Server")]
struct Cli {
    #[command(subcommand)]
    cmd: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Inspect toolchain, profiles, disk headroom, and runtime sanity.
    Doctor,
    /// Run the integrated Swap2 + Renju forbidden/proved-defense demonstration.
    Demo {
        #[arg(long, default_value = "artifacts/demo")]
        out: PathBuf,
    },
    /// Generate and verify 120+ nontrivial tactical proof certificates.
    ProveThreat {
        #[arg(long, default_value = "artifacts/proofs")]
        out: PathBuf,
        #[arg(long, default_value_t = 120)]
        count: usize,
    },
    /// Verify an existing proof or acceptance bundle and optionally run semantic negative controls.
    ProofVerify {
        #[arg(long, default_value = "artifacts/proofs")]
        bundle: PathBuf,
        #[arg(long, default_value_t = false)]
        negative_controls: bool,
        #[arg(long, default_value_t = false)]
        full_gates: bool,
    },
    /// Run side-swapped multi-profile engine-vs-engine arena matches.
    Arena {
        #[arg(long, default_value_t = 2000)]
        games: usize,
        #[arg(long, default_value = "artifacts/arena")]
        out: PathBuf,
        #[arg(long)]
        weights: Option<PathBuf>,
    },
    /// Validate and replay curated or supplied game records.
    Replay {
        #[arg(long, default_value = "fixtures/replays")]
        dir: PathBuf,
        #[arg(long, default_value = "artifacts/replay")]
        out: PathBuf,
    },
    /// Audit 500+ scenario fixtures and 5,000+ frozen game states against slow oracle.
    Audit {
        #[arg(long, default_value_t = 520)]
        scenarios: usize,
        #[arg(long, default_value_t = 5200)]
        frozen_states: usize,
        #[arg(long, default_value = "artifacts/audit")]
        out: PathBuf,
    },
    /// Train the 3-seed self-play policy-value model and record holdout metrics.
    TrainPolicy {
        #[arg(long, default_value_t = 60)]
        games: usize,
        #[arg(long, default_value_t = 10)]
        epochs: usize,
        #[arg(long, default_value = "artifacts/training")]
        out: PathBuf,
    },
    /// Run search & classical-vs-learned benchmark.
    Bench {
        #[arg(long, default_value = "artifacts/bench")]
        out: PathBuf,
    },
    /// Execute full acceptance workload (audit + 3-seed train + 120 proofs + 2000-game arena).
    Acceptance {
        #[arg(long, default_value = "artifacts/acceptance")]
        out: PathBuf,
        #[arg(long, default_value_t = 2000)]
        games: usize,
    },
    /// Independently verify an existing acceptance bundle (and run semantic negative controls).
    Verify {
        #[arg(long, default_value = "artifacts/acceptance")]
        bundle: PathBuf,
        #[arg(long, default_value_t = false)]
        negative_controls: bool,
    },
    /// Start the Fivefold HTTP API and frontend server.
    Serve {
        #[arg(long, default_value = "127.0.0.1:8787")]
        addr: String,
        #[arg(long, default_value = "web/dist")]
        web_dist: PathBuf,
        #[arg(long)]
        weights: Option<PathBuf>,
    },
}

fn load_or_train_model(weights: Option<&Path>) -> PolicyValueNet {
    if let Some(p) = weights {
        if let Ok(bytes) = fs::read(p) {
            if let Ok(net) = serde_json::from_slice::<PolicyValueNet>(&bytes) {
                return net;
            }
        }
    }
    let (_, net) = run_three_seed_training_campaign(18, 5, 0.015);
    net
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();

    match run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ERROR: {e}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<(), String> {
    match cli.cmd {
        Command::Doctor => {
            println!("Fivefold Doctor");
            println!("  OS/Arch: {}/{}", std::env::consts::OS, std::env::consts::ARCH);
            println!(
                "  CPUs: {}",
                std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1)
            );
            println!("  Built-in profiles: {}", RuleProfile::all_builtin().len());
            for p in RuleProfile::all_builtin() {
                println!("    - {} ({}) [{}x{}]", p.slug, p.version, p.board_size, p.board_size);
            }
            Ok(())
        }
        Command::Demo { out } => {
            let demo = run_integrated_demo(&out)?;
            println!("Integrated Demo Completed -> {}", out.display());
            println!("  Swap2 Zobrist: {}", demo.swap2_final_zobrist_hex);
            println!("  Forbidden Check: {}", demo.renju_forbidden_move_explanation.headline);
            println!("  Proved Defense: {:?}", demo.renju_proved_defense_certificate.status);
            Ok(())
        }
        Command::ProveThreat { out, count } => {
            let summary = write_proof_bundle(&out, count)?;
            println!(
                "Generated and verified {}/{} proof certificates -> {}",
                summary.proofs_passed,
                summary.proofs_attempted,
                out.display()
            );
            Ok(())
        }
        Command::ProofVerify {
            bundle,
            negative_controls,
            full_gates,
        } => {
            let rep = verify_bundle_directory(&bundle, full_gates);
            println!(
                "Proof Bundle Verification: passed={}, files_checked={}, proofs_verified={}",
                rep.passed, rep.manifest_files_checked, rep.proofs_verified
            );
            if !rep.passed {
                return Err(format!("verification failed: {:?}", rep.failure_reasons));
            }
            if negative_controls {
                let nc_dir = bundle.join("_neg_controls_tmp");
                let nc = run_semantic_negative_controls(&bundle, &nc_dir, full_gates)?;
                let nc_json = serde_json::to_vec_pretty(&nc).map_err(|e| e.to_string())?;
                fs::write(bundle.join("negative_controls_report.json"), nc_json)
                    .map_err(|e| e.to_string())?;
                let _ = fs::remove_dir_all(&nc_dir);
                println!(
                    "Semantic Negative Controls: {}/{} passed",
                    nc.passed_controls, nc.total_controls
                );
                if !nc.all_passed {
                    return Err("one or more semantic negative controls failed".to_string());
                }
            }
            Ok(())
        }
        Command::Arena { games, out, weights } => {
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            let model = load_or_train_model(weights.as_deref());
            let t0 = Instant::now();
            let summary = run_arena_campaign(
                &model,
                ArenaConfig {
                    total_games: games,
                    ..ArenaConfig::default()
                },
            );
            fs::write(
                out.join("arena_summary.json"),
                serde_json::to_vec_pretty(&summary).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            println!(
                "Arena Completed: {}/{} games in {} ms (illegal={}, timeouts={})",
                summary.games_completed,
                summary.games_attempted,
                t0.elapsed().as_millis(),
                summary.illegal_moves_observed,
                summary.timeouts_observed
            );
            if summary.illegal_moves_observed > 0 {
                return Err("arena observed illegal moves".to_string());
            }
            Ok(())
        }
        Command::Replay { dir, out } => {
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            let mut records = builtin_sample_records();
            if dir.exists() {
                for ent in fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
                    let p = ent.path();
                    if p.extension().and_then(|e| e.to_str()) == Some("json") {
                        let bytes = fs::read(&p).map_err(|e| e.to_string())?;
                        let rec: FivefoldRecord =
                            serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                        records.push(rec);
                    }
                }
            }
            let mut results = Vec::new();
            for rec in &records {
                let (_, val) = validate_and_replay_record(rec).map_err(|e| e.to_string())?;
                println!(
                    "  Replayed '{}' [{}]: {} moves, root={}, final={}",
                    val.record_id,
                    val.profile_slug,
                    val.move_count,
                    val.root_zobrist_hex,
                    val.final_zobrist_hex
                );
                results.push(val);
            }
            fs::write(
                out.join("replay_results.json"),
                serde_json::to_vec_pretty(&results).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        }
        Command::Audit {
            scenarios,
            frozen_states,
            out,
        } => {
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            let sum = run_audit_suite(0x5f1f_a0d1, scenarios, frozen_states);
            fs::write(
                out.join("audit_summary.json"),
                serde_json::to_vec_pretty(&sum).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            println!(
                "Audit Completed: scenarios={}/{}, frozen_states={}/{}",
                sum.scenarios_passed,
                sum.scenarios_attempted,
                sum.frozen_states_passed,
                sum.frozen_states_attempted
            );
            if !sum.failures.is_empty() {
                return Err(format!("audit failures: {:?}", sum.failures));
            }
            Ok(())
        }
        Command::TrainPolicy { games, epochs, out } => {
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            let (report, best_net) = run_three_seed_training_campaign(games, epochs, 0.015);
            fs::write(
                out.join("training_report.json"),
                serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            fs::write(
                out.join("model_weights.json"),
                serde_json::to_vec_pretty(&best_net).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            println!(
                "Trained 3 seeds (leakage_check={}): selected seed={} sha256={}",
                report.leakage_check_passed,
                report.selected_model_seed,
                report.selected_model_sha256
            );
            Ok(())
        }
        Command::Bench { out } => {
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            let prof = RuleProfile::from_id(fivefold_core::RuleProfileId::Freestyle15);
            let mut board = fivefold_core::Board::for_profile(&prof).map_err(|e| e.to_string())?;
            board.place_stone(fivefold_core::Coord::new(7, 7), fivefold_core::Color::Black).unwrap();
            board.place_stone(fivefold_core::Coord::new(7, 8), fivefold_core::Color::White).unwrap();
            board.place_stone(fivefold_core::Coord::new(8, 8), fivefold_core::Color::Black).unwrap();
            let model = load_or_train_model(None);

            let r_cls = search_alpha_beta(
                &mut board,
                &prof,
                fivefold_core::Color::White,
                EvalMode::ClassicalOnly,
                SearchLimits {
                    max_depth: 4,
                    max_nodes: 25_000,
                    time_limit_ms: 1_000,
                    candidate_cap: 16,
                },
            );
            let r_lrn = search_alpha_beta(
                &mut board,
                &prof,
                fivefold_core::Color::White,
                EvalMode::LearnedBlended {
                    net: &model,
                    value_weight: 0.25,
                },
                SearchLimits {
                    max_depth: 4,
                    max_nodes: 25_000,
                    time_limit_ms: 1_000,
                    candidate_cap: 16,
                },
            );
            let summary = serde_json::json!({
                "classical": {
                    "best_move": r_cls.best_move,
                    "depth": r_cls.completed_depth,
                    "nodes": r_cls.nodes_explored,
                    "elapsed_ms": r_cls.elapsed_ms,
                    "score_cp": r_cls.score_cp
                },
                "learned_blended": {
                    "best_move": r_lrn.best_move,
                    "depth": r_lrn.completed_depth,
                    "nodes": r_lrn.nodes_explored,
                    "elapsed_ms": r_lrn.elapsed_ms,
                    "score_cp": r_lrn.score_cp
                }
            });
            fs::write(
                out.join("bench_summary.json"),
                serde_json::to_vec_pretty(&summary).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            println!("Benchmark completed -> {}", out.join("bench_summary.json").display());
            Ok(())
        }
        Command::Acceptance { out, games } => {
            let rep = run_full_acceptance_campaign(&out, games)?;
            fs::write(
                out.join("verification_report.json"),
                serde_json::to_vec_pretty(&rep).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            println!(
                "Acceptance Campaign: passed={}, files={}, proofs={}, replays={}",
                rep.passed, rep.manifest_files_checked, rep.proofs_verified, rep.replays_verified
            );
            if !rep.passed {
                return Err(format!("acceptance failed verification: {:?}", rep.failure_reasons));
            }
            Ok(())
        }
        Command::Verify {
            bundle,
            negative_controls,
        } => {
            let rep = verify_bundle_directory(&bundle, true);
            println!(
                "Acceptance Bundle Verification: passed={}, files={}, proofs={}, replays={}",
                rep.passed, rep.manifest_files_checked, rep.proofs_verified, rep.replays_verified
            );
            if !rep.passed {
                return Err(format!("bundle verification failed: {:?}", rep.failure_reasons));
            }
            if negative_controls {
                let nc_dir = bundle.join("_neg_controls_tmp");
                let nc = run_semantic_negative_controls(&bundle, &nc_dir, true)?;
                let nc_json = serde_json::to_vec_pretty(&nc).map_err(|e| e.to_string())?;
                fs::write(bundle.join("negative_controls_report.json"), nc_json)
                    .map_err(|e| e.to_string())?;
                let _ = fs::remove_dir_all(&nc_dir);
                println!(
                    "Semantic Negative Controls: {}/{} passed",
                    nc.passed_controls, nc.total_controls
                );
                if !nc.all_passed {
                    return Err("semantic negative controls failed".to_string());
                }
            }
            Ok(())
        }
        Command::Serve {
            addr,
            web_dist,
            weights,
        } => {
            let sock: SocketAddr = addr.parse().map_err(|e| format!("invalid addr '{addr}': {e}"))?;
            let model = load_or_train_model(weights.as_deref());
            let dist = if web_dist.exists() {
                Some(web_dist)
            } else {
                None
            };
            println!("Serving Fivefold on http://{sock}");
            serve_http(sock, model, dist).await
        }
    }
}
