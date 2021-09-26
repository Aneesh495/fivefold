use serde::{Deserialize, Serialize};

use crate::model::PolicyValueNet;
use crate::trainer::{evaluate_on_split, TrainingSample};

/// Comparative ablation across baselines and learned models on a locked holdout split.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvalAblationReport {
    pub holdout_samples: usize,
    pub random_top1_acc: f64,
    pub classical_top1_acc: f64,
    pub learned_top1_mean: f64,
    pub learned_top1_stddev: f64,
    pub learned_top3_mean: f64,
    pub classical_value_mse: f64,
    pub learned_value_mse_mean: f64,
    pub learned_beats_classical_on_top1: bool,
    pub takeaway: String,
}

/// Evaluates random, classical heuristic, and multiple trained seed models on the exact same
/// locked holdout samples, reporting honest mean/stddev and when simpler methods remain competitive.
pub fn run_eval_ablation(
    holdout: &[TrainingSample],
    models: &[PolicyValueNet],
) -> EvalAblationReport {
    if holdout.is_empty() || models.is_empty() {
        return EvalAblationReport {
            holdout_samples: holdout.len(),
            random_top1_acc: 0.0,
            classical_top1_acc: 0.0,
            learned_top1_mean: 0.0,
            learned_top1_stddev: 0.0,
            learned_top3_mean: 0.0,
            classical_value_mse: 0.0,
            learned_value_mse_mean: 0.0,
            learned_beats_classical_on_top1: false,
            takeaway: "Insufficient holdout samples or models for ablation.".to_string(),
        };
    }

    let random_top1_acc: f64 = holdout
        .iter()
        .map(|s| 1.0 / (s.candidate_features.len().max(1) as f64))
        .sum::<f64>()
        / (holdout.len() as f64);

    let mut top1_vals = Vec::with_capacity(models.len());
    let mut top3_vals = Vec::with_capacity(models.len());
    let mut mse_vals = Vec::with_capacity(models.len());
    let mut cls_top1 = 0.0;
    let mut cls_mse = 0.0;

    for (idx, net) in models.iter().enumerate() {
        let m = evaluate_on_split(net, holdout);
        if idx == 0 {
            cls_top1 = m.classical_baseline_top1_acc;
            cls_mse = m.classical_baseline_value_mse;
        }
        top1_vals.push(m.policy_top1_acc);
        top3_vals.push(m.policy_top3_acc);
        mse_vals.push(m.value_mse);
    }

    let k = models.len() as f64;
    let learned_top1_mean = top1_vals.iter().sum::<f64>() / k;
    let learned_top3_mean = top3_vals.iter().sum::<f64>() / k;
    let learned_value_mse_mean = mse_vals.iter().sum::<f64>() / k;
    let var = top1_vals
        .iter()
        .map(|v| (v - learned_top1_mean).powi(2))
        .sum::<f64>()
        / k;
    let learned_top1_stddev = var.sqrt();
    let learned_beats_classical_on_top1 = learned_top1_mean > cls_top1;

    let takeaway = if learned_beats_classical_on_top1 {
        format!(
            "Learned policy ({:.3} +/- {:.3}) outperformed classical baseline ({:.3}) on holdout top-1; ML remains restricted to move ordering and soft leaf blending.",
            learned_top1_mean, learned_top1_stddev, cls_top1
        )
    } else {
        format!(
            "Classical heuristic ({:.3}) matched or exceeded learned policy ({:.3} +/- {:.3}) on holdout top-1; tactical pattern rules remain primary.",
            cls_top1, learned_top1_mean, learned_top1_stddev
        )
    };

    EvalAblationReport {
        holdout_samples: holdout.len(),
        random_top1_acc,
        classical_top1_acc: cls_top1,
        learned_top1_mean,
        learned_top1_stddev,
        learned_top3_mean,
        classical_value_mse: cls_mse,
        learned_value_mse_mean,
        learned_beats_classical_on_top1,
        takeaway,
    }
}
