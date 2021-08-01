pub mod classical;
pub mod features;
pub mod model;
pub mod trainer;

pub use classical::{evaluate_classical, EvalBreakdown};
pub use features::{
    extract_board_features, extract_move_features, BOARD_FEATURE_DIM, MOVE_FEATURE_DIM,
};
pub use model::{HoldoutEvalMetrics, PolicyValueNet, TrainEpochMetrics};
pub use trainer::{
    check_split_leakage, evaluate_on_split, generate_self_play_dataset,
    run_three_seed_training_campaign, score_move_with_policy, train_policy_value_net,
    SeedRunSummary, TrainingCampaignReport, TrainingSample,
};
