pub mod ablation;
pub mod calibration;
pub mod classical;
pub mod dataset_io;
pub mod features;
pub mod model;
pub mod shape_table;
pub mod trainer;

pub use ablation::{run_eval_ablation, EvalAblationReport};
pub use calibration::{evaluate_value_calibration, CalibrationBin, ValueCalibrationReport};
pub use classical::{evaluate_classical, EvalBreakdown};
pub use dataset_io::{summarize_dataset_split, DatasetManifest};
pub use features::{
    extract_board_features, extract_move_features, BOARD_FEATURE_DIM, MOVE_FEATURE_DIM,
};
pub use model::{HoldoutEvalMetrics, PolicyValueNet, TrainEpochMetrics};
pub use shape_table::{evaluate_shape_and_foul_pressure, ShapeAndFoulMetrics};
pub use trainer::{
    check_split_leakage, evaluate_on_split, generate_self_play_dataset,
    run_three_seed_training_campaign, score_move_with_policy, train_policy_value_net,
    SeedRunSummary, TrainingCampaignReport, TrainingSample,
};
