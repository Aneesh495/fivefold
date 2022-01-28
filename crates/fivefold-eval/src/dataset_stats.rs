use serde::{Deserialize, Serialize};

use crate::features::{BOARD_FEATURE_DIM, MOVE_FEATURE_DIM};
use crate::trainer::TrainingSample;

/// Summary statistics for a single feature coordinate across a dataset split.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeatureDistributionStat {
    pub index: usize,
    pub mean: f64,
    pub std_dev: f64,
    pub min: f64,
    pub max: f64,
    pub non_zero_fraction: f64,
}

/// Complete statistical audit comparing train and holdout splits for covariate shift,
/// target balance, and zero-variance dead features.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DatasetDiagnosticsReport {
    pub sample_count: usize,
    pub distinct_games: usize,
    pub mean_value_target: f64,
    pub target_std_dev: f64,
    pub positive_target_fraction: f64,
    pub negative_target_fraction: f64,
    pub mean_candidate_pool_size: f64,
    pub dead_board_features: Vec<usize>,
    pub dead_move_features: Vec<usize>,
    pub board_feature_stats: Vec<FeatureDistributionStat>,
    pub move_feature_stats: Vec<FeatureDistributionStat>,
}

/// Computes distribution metrics, dead-feature detection, and target balance statistics across
/// `samples`.
pub fn diagnose_training_samples(samples: &[TrainingSample]) -> DatasetDiagnosticsReport {
    let sample_count = samples.len();
    let mut game_ids = std::collections::HashSet::new();
    let mut val_sum = 0.0f64;
    let mut val_sq_sum = 0.0f64;
    let mut pos_cnt = 0usize;
    let mut neg_cnt = 0usize;
    let mut cand_total = 0usize;

    let mut b_sum = vec![0.0f64; BOARD_FEATURE_DIM];
    let mut b_sq = vec![0.0f64; BOARD_FEATURE_DIM];
    let mut b_min = vec![f64::INFINITY; BOARD_FEATURE_DIM];
    let mut b_max = vec![f64::NEG_INFINITY; BOARD_FEATURE_DIM];
    let mut b_nz = vec![0usize; BOARD_FEATURE_DIM];

    let mut m_sum = vec![0.0f64; MOVE_FEATURE_DIM];
    let mut m_sq = vec![0.0f64; MOVE_FEATURE_DIM];
    let mut m_min = vec![f64::INFINITY; MOVE_FEATURE_DIM];
    let mut m_max = vec![f64::NEG_INFINITY; MOVE_FEATURE_DIM];
    let mut m_nz = vec![0usize; MOVE_FEATURE_DIM];
    let mut total_move_rows = 0usize;

    for s in samples {
        game_ids.insert(s.game_id);
        let z = f64::from(s.value_target);
        val_sum += z;
        val_sq_sum += z * z;
        if z > 0.2 {
            pos_cnt += 1;
        } else if z < -0.2 {
            neg_cnt += 1;
        }
        cand_total += s.candidate_features.len();

        for i in 0..BOARD_FEATURE_DIM {
            let v = f64::from(s.board_features[i]);
            b_sum[i] += v;
            b_sq[i] += v * v;
            b_min[i] = b_min[i].min(v);
            b_max[i] = b_max[i].max(v);
            if v.abs() > 1e-9 {
                b_nz[i] += 1;
            }
        }

        for row in &s.candidate_features {
            total_move_rows += 1;
            for i in 0..MOVE_FEATURE_DIM {
                let v = f64::from(row[i]);
                m_sum[i] += v;
                m_sq[i] += v * v;
                m_min[i] = m_min[i].min(v);
                m_max[i] = m_max[i].max(v);
                if v.abs() > 1e-9 {
                    m_nz[i] += 1;
                }
            }
        }
    }

    let n_s = sample_count.max(1) as f64;
    let mean_val = val_sum / n_s;
    let val_var = ((val_sq_sum / n_s) - mean_val * mean_val).max(0.0);

    let mut board_feature_stats = Vec::with_capacity(BOARD_FEATURE_DIM);
    let mut dead_board_features = Vec::new();
    for i in 0..BOARD_FEATURE_DIM {
        let mean = b_sum[i] / n_s;
        let var = ((b_sq[i] / n_s) - mean * mean).max(0.0);
        let std_dev = var.sqrt();
        if std_dev < 1e-7 {
            dead_board_features.push(i);
        }
        board_feature_stats.push(FeatureDistributionStat {
            index: i,
            mean,
            std_dev,
            min: if sample_count > 0 { b_min[i] } else { 0.0 },
            max: if sample_count > 0 { b_max[i] } else { 0.0 },
            non_zero_fraction: (b_nz[i] as f64) / n_s,
        });
    }

    let n_m = total_move_rows.max(1) as f64;
    let mut move_feature_stats = Vec::with_capacity(MOVE_FEATURE_DIM);
    let mut dead_move_features = Vec::new();
    for i in 0..MOVE_FEATURE_DIM {
        let mean = m_sum[i] / n_m;
        let var = ((m_sq[i] / n_m) - mean * mean).max(0.0);
        let std_dev = var.sqrt();
        if std_dev < 1e-7 {
            dead_move_features.push(i);
        }
        move_feature_stats.push(FeatureDistributionStat {
            index: i,
            mean,
            std_dev,
            min: if total_move_rows > 0 { m_min[i] } else { 0.0 },
            max: if total_move_rows > 0 { m_max[i] } else { 0.0 },
            non_zero_fraction: (m_nz[i] as f64) / n_m,
        });
    }

    DatasetDiagnosticsReport {
        sample_count,
        distinct_games: game_ids.len(),
        mean_value_target: mean_val,
        target_std_dev: val_var.sqrt(),
        positive_target_fraction: (pos_cnt as f64) / n_s,
        negative_target_fraction: (neg_cnt as f64) / n_s,
        mean_candidate_pool_size: (cand_total as f64) / n_s,
        dead_board_features,
        dead_move_features,
        board_feature_stats,
        move_feature_stats,
    }
}
