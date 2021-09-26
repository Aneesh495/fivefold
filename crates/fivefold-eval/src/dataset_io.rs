use std::collections::HashSet;
use serde::{Deserialize, Serialize};

use crate::trainer::{check_split_leakage, TrainingSample};

/// Machine-readable manifest summarizing a generated self-play dataset split.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DatasetManifest {
    pub schema_version: String,
    pub dataset_sha256: String,
    pub train_games: usize,
    pub holdout_games: usize,
    pub train_samples: usize,
    pub holdout_samples: usize,
    pub avg_candidates_per_sample: f64,
    pub zero_leakage_verified: bool,
}

/// Builds a `DatasetManifest` verifying strict train/holdout game_id disjointness.
pub fn summarize_dataset_split(
    train: &[TrainingSample],
    holdout: &[TrainingSample],
    dataset_sha256: &str,
) -> DatasetManifest {
    let train_games: HashSet<usize> = train.iter().map(|s| s.game_id).collect();
    let holdout_games: HashSet<usize> = holdout.iter().map(|s| s.game_id).collect();
    let total_samples = train.len() + holdout.len();
    let cand_sum: usize = train
        .iter()
        .chain(holdout.iter())
        .map(|s| s.candidate_features.len())
        .sum();
    let avg_cands = if total_samples > 0 {
        cand_sum as f64 / total_samples as f64
    } else {
        0.0
    };

    DatasetManifest {
        schema_version: "fivefold-dataset-v1".to_string(),
        dataset_sha256: dataset_sha256.to_string(),
        train_games: train_games.len(),
        holdout_games: holdout_games.len(),
        train_samples: train.len(),
        holdout_samples: holdout.len(),
        avg_candidates_per_sample: avg_cands,
        zero_leakage_verified: check_split_leakage(train, holdout),
    }
}
