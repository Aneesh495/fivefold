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

// Center each stream at its first represented feature value. Its absolute
// mean is reconstructed only for display; squared deviations never subtract
// two large raw moments. Values originate as f32, so finite differences fit f64.
#[derive(Clone, Default)]
struct Centered {
    n: usize,
    anchor: f64,
    mean: f64,
    m2: f64,
}

impl Centered {
    fn push(&mut self, x: f64) {
        if self.n == 0 {
            self.anchor = x;
        }
        self.n += 1;
        let residual = x - self.anchor;
        let delta = residual - self.mean;
        self.mean += delta / self.n as f64;
        self.m2 += delta * (residual - self.mean);
    }

    fn mean(&self) -> f64 {
        self.anchor + self.mean
    }

    fn variance(&self) -> f64 {
        (self.m2 / self.n.max(1) as f64).max(0.0)
    }
}

/// Computes distribution metrics, dead-feature detection, and target balance statistics across
/// `samples`.
pub fn diagnose_training_samples(samples: &[TrainingSample]) -> DatasetDiagnosticsReport {
    let sample_count = samples.len();
    let mut game_ids = std::collections::HashSet::new();
    let mut target = Centered::default();
    let mut pos_cnt = 0usize;
    let mut neg_cnt = 0usize;
    let mut cand_total = 0usize;

    let mut board = vec![Centered::default(); BOARD_FEATURE_DIM];
    let mut b_min = vec![f64::INFINITY; BOARD_FEATURE_DIM];
    let mut b_max = vec![f64::NEG_INFINITY; BOARD_FEATURE_DIM];
    let mut b_nz = vec![0usize; BOARD_FEATURE_DIM];

    let mut moves = vec![Centered::default(); MOVE_FEATURE_DIM];
    let mut m_min = vec![f64::INFINITY; MOVE_FEATURE_DIM];
    let mut m_max = vec![f64::NEG_INFINITY; MOVE_FEATURE_DIM];
    let mut m_nz = vec![0usize; MOVE_FEATURE_DIM];
    let mut total_move_rows = 0usize;

    for s in samples {
        game_ids.insert(s.game_id);
        let z = f64::from(s.value_target);
        target.push(z);
        if z > 0.2 {
            pos_cnt += 1;
        } else if z < -0.2 {
            neg_cnt += 1;
        }
        cand_total += s.candidate_features.len();

        for i in 0..BOARD_FEATURE_DIM {
            let v = f64::from(s.board_features[i]);
            board[i].push(v);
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
                moves[i].push(v);
                m_min[i] = m_min[i].min(v);
                m_max[i] = m_max[i].max(v);
                if v.abs() > 1e-9 {
                    m_nz[i] += 1;
                }
            }
        }
    }

    let n_s = sample_count.max(1) as f64;
    let mean_val = target.mean();
    let val_var = target.variance();

    let mut board_feature_stats = Vec::with_capacity(BOARD_FEATURE_DIM);
    let mut dead_board_features = Vec::new();
    for i in 0..BOARD_FEATURE_DIM {
        let mean = board[i].mean();
        let var = board[i].variance();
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
        let mean = moves[i].mean();
        let var = moves[i].variance();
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

#[cfg(test)]
mod offset_feature_tests {
    use super::*;

    #[test]
    fn synthetic_game_features_keep_small_representable_variation() {
        let base = 2_f32.powi(25);
        let samples: Vec<_> = (0..256)
            .map(|i| {
                let value = base + if i % 128 == 0 { 4.0 } else { 0.0 };
                TrainingSample {
                    game_id: i,
                    board_features: [value; BOARD_FEATURE_DIM],
                    candidate_features: vec![[value; MOVE_FEATURE_DIM]],
                    candidate_classical_scores: vec![0],
                    chosen_index: 0,
                    classical_best_index: 0,
                    value_target: 0.0,
                    classical_eval_norm: 0.0,
                }
            })
            .collect();
        // Exact population variance of two 4's and 254 zeros in shifted coordinates.
        let expected = (16.0_f64 * 127.0 / (128.0 * 128.0)).sqrt();
        let report = diagnose_training_samples(&samples);
        assert!((report.board_feature_stats[0].std_dev - expected).abs() < 1e-12);
        assert!((report.move_feature_stats[0].std_dev - expected).abs() < 1e-12);
        assert!(report.dead_board_features.is_empty());
        assert!(report.dead_move_features.is_empty());
        assert_eq!(report.target_std_dev, 0.0);
        let empty = diagnose_training_samples(&[]);
        assert_eq!(empty.target_std_dev, 0.0);
        assert_eq!(empty.board_feature_stats[0].std_dev, 0.0);
    }
}
