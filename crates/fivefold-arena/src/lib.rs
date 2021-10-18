pub mod acceptance;
pub mod arena;
pub mod audit;
pub mod benchmarks;
pub mod match_pgn;
pub mod proof_suite;

pub use acceptance::{
    run_full_acceptance_campaign, run_integrated_demo, write_proof_bundle, DemoOutput,
    HardwareEnvironment,
};
pub use arena::{run_arena_campaign, ArenaConfig};
pub use audit::run_audit_suite;
pub use benchmarks::{
    run_benchmark_suite, BenchmarkSuiteReport, ProofFrontierEntry, SearchComparisonEntry,
};
pub use match_pgn::MatchTranscript;
pub use proof_suite::generate_and_verify_proof_batch;
