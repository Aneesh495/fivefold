mod diagnostics_export;
mod gomocup_repl;

use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::{Parser, Subcommand};

use fivefold_arena::{
    build_frozen_opening_suite, run_arena_campaign, run_audit_suite, run_benchmark_suite,
    run_full_acceptance_campaign, run_integrated_demo, write_proof_bundle, ArenaConfig,
};
use fivefold_core::{
    catalog_rif_openings_with_signatures, validate_and_replay_record, FivefoldRecord, RuleProfile,
};
use fivefold_eval::{run_three_seed_training_campaign, PolicyValueNet};
use fivefold_server::{builtin_sample_records, serve_http};
use fivefold_threat::{audit_proof_certificate_structure, run_motif_proof_benchmark};
use fivefold_verify::{
    build_evidence_index, run_oracle_differential_check, run_semantic_negative_controls,
    verify_bundle_directory,
};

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
        #[arg(long, default_value_t = false)]
        e2e_verified: bool,
        #[arg(long, default_value_t = false)]
        release_verified: bool,
    },
    /// Generate frozen Swap2/Soosyrv/RIF opening catalog and verify D4 distinctness.
    Openings {
        #[arg(long, default_value = "artifacts/openings")]
        out: PathBuf,
    },
    /// Run built-in motif proof benchmarks and emit DAG structure audit reports.
    ProofAudit {
        #[arg(long, default_value = "artifacts/proof_audit")]
        out: PathBuf,
    },
    /// Cross-check incremental Board, Renju recursion, SlowBoardOracle, and FEN roundtrips.
    DifferentialCheck {
        #[arg(long, default_value_t = 30)]
        sequences: usize,
        #[arg(long, default_value_t = 40)]
        plies: usize,
    },
    /// Run cross-crate invariant diagnostics and export JSON/Markdown readiness reports.
    Diagnostics {
        #[arg(long, default_value = "artifacts/diagnostics")]
        out: PathBuf,
    },
    /// Run interactive stdin/stdout Gomocup / Piskvork wire protocol engine loop.
    Gomocup {
        #[arg(long, default_value = "freestyle")]
        profile: String,
        #[arg(long)]
        weights: Option<PathBuf>,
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

fn load_or_train_model(weights: Option<&Path>) -> Result<PolicyValueNet, String> {
    if let Some(path) = weights {
        let bytes = fs::read(path)
            .map_err(|error| format!("could not read weights {}: {error}", path.display()))?;
        return serde_json::from_slice(&bytes)
            .map_err(|error| format!("could not parse weights {}: {error}", path.display()));
    }
    let (_, net) = run_three_seed_training_campaign(18, 5, 0.015);
    Ok(net)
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
                let nc_dir = std::env::temp_dir().join("fivefold_proof_verify_nc_tmp");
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
            let model = load_or_train_model(weights.as_deref())?;
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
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
            if !dir.is_dir() {
                return Err(format!("replay directory not found: {}", dir.display()));
            }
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
            if epochs == 0 {
                return Err("--epochs must be at least 1".to_string());
            }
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
            let model = load_or_train_model(None)?;
            let report = run_benchmark_suite(&model);
            fs::write(
                out.join("bench_summary.json"),
                serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            println!(
                "Benchmark completed ({} frontier items, {} search comparisons) -> {}",
                report.proof_frontier.len(),
                report.search_comparison.len(),
                out.join("bench_summary.json").display()
            );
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
            e2e_verified,
            release_verified,
        } => {
            let rep = verify_bundle_directory(&bundle, true);
            println!(
                "Acceptance Bundle Verification: passed={}, files={}, proofs={}, replays={}",
                rep.passed, rep.manifest_files_checked, rep.proofs_verified, rep.replays_verified
            );
            if !rep.passed {
                return Err(format!("bundle verification failed: {:?}", rep.failure_reasons));
            }
            let mut nc_opt = None;
            if negative_controls {
                let nc_dir = std::env::temp_dir().join("fivefold_verify_nc_tmp");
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
                nc_opt = Some(nc);
            }
            let idx = build_evidence_index(&rep, nc_opt.as_ref(), e2e_verified, release_verified);
            fs::write(
                bundle.join("evidence_index.json"),
                serde_json::to_vec_pretty(&idx).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        }
        Command::Openings { out } => {
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            let catalog = catalog_rif_openings_with_signatures();
            let suite = build_frozen_opening_suite(2026);
            fs::write(
                out.join("rif26_signatures.json"),
                serde_json::to_vec_pretty(&catalog).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            fs::write(
                out.join("frozen_opening_suite.json"),
                serde_json::to_vec_pretty(&suite).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            println!(
                "Exported {} RIF openings and {} frozen suite lines (sha256={})",
                catalog.len(),
                suite.lines.len(),
                suite.suite_sha256
            );
            Ok(())
        }
        Command::ProofAudit { out } => {
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            let bench = run_motif_proof_benchmark();
            let mut reports = Vec::with_capacity(bench.len());
            let mut passed_count = 0usize;
            for (id, passed, cert) in bench {
                if passed {
                    passed_count += 1;
                } else {
                    eprintln!("Motif proof failed: {id}: {:?}", cert.status);
                }
                let audit = audit_proof_certificate_structure(&cert);
                fs::write(out.join(format!("{id}_audit.md")), &audit.markdown_summary)
                    .map_err(|e| e.to_string())?;
                reports.push(audit);
            }
            fs::write(
                out.join("motif_audits.json"),
                serde_json::to_vec_pretty(&reports).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            println!("Motif Proof Audit: {passed_count}/{} templates passed", reports.len());
            if passed_count != reports.len() {
                return Err("one or more motif proof benchmarks failed".to_string());
            }
            Ok(())
        }
        Command::DifferentialCheck { sequences, plies } => {
            let report = run_oracle_differential_check(2026_09_30, sequences, plies);
            println!(
                "Differential Check: sequences={}, states={}, fen_roundtrips={}, passed={}, mismatches={}",
                report.sequences_tested,
                report.states_compared,
                report.fen_roundtrips_checked,
                report.all_passed,
                report.mismatches.len()
            );
            if !report.all_passed {
                return Err(format!("differential mismatches: {:?}", report.mismatches));
            }
            Ok(())
        }
        Command::Diagnostics { out } => {
            let rep = diagnostics_export::run_full_system_diagnostics(&out)?;
            println!(
                "System Diagnostics: all_checks_passed={}, d4={}, renju={}/{}, motifs={}/{}, diff_states={}, corrupt={}/{}, corpus={}/{}",
                rep.all_checks_passed,
                rep.d4_axioms_valid,
                rep.renju_curriculum_passed,
                rep.renju_curriculum_total,
                rep.motif_proof_passed,
                rep.motif_proof_total,
                rep.differential_states_checked,
                rep.corruption_probes_rejected,
                rep.corruption_probes_total,
                rep.replay_corpus_passed,
                rep.replay_corpus_total
            );
            if !rep.all_checks_passed {
                return Err("one or more system diagnostics checks failed".to_string());
            }
            Ok(())
        }
        Command::Gomocup { profile, weights } => {
            let prof = RuleProfile::from_slug(&profile).map_err(|e| e.to_string())?;
            let model = load_or_train_model(weights.as_deref())?;
            gomocup_repl::run_gomocup_stdio_loop(&prof, &model)
        }
        Command::Serve {
            addr,
            web_dist,
            weights,
        } => {
            let sock: SocketAddr = addr.parse().map_err(|e| format!("invalid addr '{addr}': {e}"))?;
            let model = load_or_train_model(weights.as_deref())?;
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
