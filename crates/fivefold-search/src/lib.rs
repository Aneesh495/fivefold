pub mod alphabeta;
pub mod aspiration_pvs;
pub mod bench_suite;
pub mod endgame_db;
pub mod endgame_patterns;
pub mod engine;
pub mod iterative_controller;
pub mod lazy_smp_search;
pub mod mcts_pu;
pub mod minimax;
pub mod multi_pv;
pub mod quiescence;
pub mod small_solver;
pub mod swap_evaluator;
pub mod transposition_table;

pub use alphabeta::{search_alpha_beta, AlphaBetaResult, EvalMode, RootCandidateAdvice, SearchLimits};
pub use aspiration_pvs::{search_aspiration_pvs, AspirationConfig, AspirationSearchResult};
pub use bench_suite::{
    run_search_kernel_microbenchmark, SearchLatencySummary, SearchProfileBenchmarkRow,
};
pub use endgame_db::{BoundedEndgameDb, EndgameEntry, TablebaseVerdict};
pub use endgame_patterns::{resolve_tempo_race, TempoRaceReport, TempoRaceVerdict};
pub use engine::{
    choose_engine_action, AdviceCertainty, EngineAdvice, EngineConfig, RootCandidateAdviceWrapper,
};
pub use iterative_controller::{
    compute_phase_budget, run_controlled_search, ControlledSearchReport, IterationTelemetry,
    TimeManagerConfig,
};
pub use lazy_smp_search::{
    run_parallel_root_search, ParallelRootCandidate, ParallelSearchReport,
};
pub use mcts_pu::{run_puct_guide, PuctChildStat, PuctConfig, PuctSearchReport};
pub use minimax::{solve_minimax_exact, MinimaxOutcome, MinimaxResult};
pub use multi_pv::{search_multi_pv, MultiPvLine};
pub use quiescence::{search_threat_quiescence, QuiescenceReport};
pub use small_solver::{
    deduplicate_root_moves_by_d4, solve_small_board_cross_checked, SmallBoardExactReport,
};
pub use swap_evaluator::{
    evaluate_swap_decision, rank_soosyrv_fifth_proposals, RankedFifthProposal,
    SwapEvaluationReport,
};
pub use transposition_table::{TtBoundKind, TtSlotEntry, TtTelemetry, TwoTierTranspositionTable};
