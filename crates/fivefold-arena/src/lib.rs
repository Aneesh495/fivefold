pub mod acceptance;
pub mod arena;
pub mod audit;
pub mod benchmarks;
pub mod cross_engine_arbiter;
pub mod elo_estimator;
pub mod match_pgn;
pub mod match_report;
pub mod opening_suite;
pub mod proof_suite;
pub mod swiss_tournament;

pub use acceptance::{
    run_full_acceptance_campaign, run_integrated_demo, write_proof_bundle, DemoOutput,
    HardwareEnvironment,
};
pub use arena::{run_arena_campaign, ArenaConfig};
pub use audit::run_audit_suite;
pub use benchmarks::{
    run_benchmark_suite, BenchmarkSuiteReport, ProofFrontierEntry, SearchComparisonEntry,
};
pub use cross_engine_arbiter::{
    run_cross_engine_arbiter, ArbiterEngineKind, ArbiterGameRecord, ArbiterMatchSummary,
};
pub use elo_estimator::{arena_score_bounds, compare_arena_profile_mix, compute_elo_from_arena, ArenaScoreBounds, EloComparisonReport, ProfileMixComparison};
pub use match_pgn::MatchTranscript;
pub use match_report::{build_arena_rollup_report, ArenaRollupReport};
pub use opening_suite::{build_frozen_opening_suite, FrozenOpeningLine, FrozenOpeningSuite};
pub use proof_suite::generate_and_verify_proof_batch;
pub use swiss_tournament::{
    run_swiss_tournament, SwissCompetitor, SwissStandingRow, SwissTournamentReport,
};
