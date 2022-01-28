pub mod ablation;
pub mod calibration;
pub mod checkpoint_store;
pub mod classical;
pub mod dataset_io;
pub mod dataset_stats;
pub mod features;
pub mod model;
pub mod opening_prior_table;
pub mod policy_priors;
pub mod selfplay_curriculum;
pub mod shape_table;
pub mod tactical_eval_v2;
pub mod td_learner;
pub mod trainer;

pub use ablation::{run_eval_ablation, EvalAblationReport};
pub use calibration::{evaluate_value_calibration, CalibrationBin, ValueCalibrationReport};
pub use checkpoint_store::{
    compare_model_weights, load_verified_checkpoint, save_verified_checkpoint, ModelDriftMetrics,
};
pub use classical::{evaluate_classical, EvalBreakdown};
pub use dataset_io::{summarize_dataset_split, DatasetManifest};
pub use dataset_stats::{
    diagnose_training_samples, DatasetDiagnosticsReport, FeatureDistributionStat,
};
pub use features::{
    extract_board_features, extract_move_features, BOARD_FEATURE_DIM, MOVE_FEATURE_DIM,
};
pub use model::{HoldoutEvalMetrics, PolicyValueNet, TrainEpochMetrics};
pub use opening_prior_table::{
    evaluate_opening_balance_table, OpeningBalanceTable, OpeningChoicePrior,
};
pub use policy_priors::{
    compute_move_priors, normalized_prior_entropy, softmax_logits, CandidatePrior, PriorConfig,
};
pub use selfplay_curriculum::{
    generate_mixed_profile_curriculum, CurriculumGenStats, CurriculumSchedule,
};
pub use shape_table::{evaluate_shape_and_foul_pressure, ShapeAndFoulMetrics};
pub use tactical_eval_v2::{evaluate_tactical_v2, TacticalEvalV2Breakdown};
pub use td_learner::{
    compute_value_mse, fine_tune_value_td_lambda, TdEpochStat, TdLearnerConfig, TdTrainingSummary,
};
pub use trainer::{
    check_split_leakage, evaluate_on_split, generate_self_play_dataset,
    run_three_seed_training_campaign, score_move_with_policy, train_policy_value_net,
    SeedRunSummary, TrainingCampaignReport, TrainingSample,
};
