use serde::{Deserialize, Serialize};

use crate::model::PolicyValueNet;
use crate::trainer::TrainingSample;

/// Single reliability bin for value-head calibration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalibrationBin {
    pub bin_index: usize,
    pub sample_count: usize,
    pub mean_predicted_prob: f64,
    pub empirical_win_rate: f64,
}

/// Calibration metrics (ECE, Brier score, and reliability bins) for a value model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValueCalibrationReport {
    pub sample_count: usize,
    pub expected_calibration_error: f64,
    pub learned_brier_score: f64,
    pub classical_brier_score: f64,
    pub bins: Vec<CalibrationBin>,
}

/// Evaluates probability calibration of `PolicyValueNet` vs the classical baseline on `samples`.
pub fn evaluate_value_calibration(
    net: &PolicyValueNet,
    samples: &[TrainingSample],
    num_bins: usize,
) -> ValueCalibrationReport {
    let k = num_bins.max(2);
    let mut bin_counts = vec![0usize; k];
    let mut bin_pred_sum = vec![0.0f64; k];
    let mut bin_emp_sum = vec![0.0f64; k];
    let mut learned_brier = 0.0f64;
    let mut classical_brier = 0.0f64;

    for s in samples {
        let pred_v = f64::from(net.forward_value(&s.board_features));
        let pred_p = ((pred_v + 1.0) * 0.5).clamp(0.0, 1.0);
        let cls_p = ((f64::from(s.classical_eval_norm) + 1.0) * 0.5).clamp(0.0, 1.0);
        let emp_y = ((f64::from(s.value_target) + 1.0) * 0.5).clamp(0.0, 1.0);

        learned_brier += (pred_p - emp_y).powi(2);
        classical_brier += (cls_p - emp_y).powi(2);

        let b = ((pred_p * (k as f64)).floor() as usize).min(k - 1);
        bin_counts[b] += 1;
        bin_pred_sum[b] += pred_p;
        bin_emp_sum[b] += emp_y;
    }

    let n = samples.len().max(1) as f64;
    let mut ece = 0.0f64;
    let mut bins = Vec::with_capacity(k);
    for b in 0..k {
        let cnt = bin_counts[b];
        if cnt > 0 {
            let mp = bin_pred_sum[b] / (cnt as f64);
            let ew = bin_emp_sum[b] / (cnt as f64);
            ece += ((cnt as f64) / n) * (mp - ew).abs();
            bins.push(CalibrationBin {
                bin_index: b,
                sample_count: cnt,
                mean_predicted_prob: mp,
                empirical_win_rate: ew,
            });
        }
    }

    ValueCalibrationReport {
        sample_count: samples.len(),
        expected_calibration_error: ece,
        learned_brier_score: learned_brier / n,
        classical_brier_score: classical_brier / n,
        bins,
    }
}
