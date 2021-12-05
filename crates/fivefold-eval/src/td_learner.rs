use serde::{Deserialize, Serialize};

use crate::features::BOARD_FEATURE_DIM;
use crate::model::{PolicyValueNet, VALUE_HIDDEN};
use crate::trainer::TrainingSample;

/// Hyperparameters governing TD(lambda) value-head fine-tuning over game trajectories.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TdLearnerConfig {
    pub lambda: f32,
    pub gamma: f32,
    pub learning_rate: f32,
    pub l2_decay: f32,
    pub grad_clip: f32,
    pub epochs: usize,
}

impl Default for TdLearnerConfig {
    fn default() -> Self {
        Self {
            lambda: 0.70,
            gamma: 0.99,
            learning_rate: 0.008,
            l2_decay: 1e-4,
            grad_clip: 2.0,
            epochs: 6,
        }
    }
}

/// Metrics logged for one TD(lambda) trajectory epoch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TdEpochStat {
    pub epoch: usize,
    pub trajectory_count: usize,
    pub mean_td_error: f64,
    pub value_mse: f64,
    pub weight_l2_norm: f64,
}

/// Summary report returned after TD(lambda) value calibration on self-play episodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TdTrainingSummary {
    pub initial_mse: f64,
    pub final_mse: f64,
    pub epoch_stats: Vec<TdEpochStat>,
    pub updated_weights_sha256: String,
}

/// Runs TD(lambda) backward-view value updates across episode-grouped `TrainingSample`s
/// (grouped sequentially by `sample.game_id`), returning both initial and final MSE.
pub fn fine_tune_value_td_lambda(
    net: &mut PolicyValueNet,
    samples: &[TrainingSample],
    cfg: TdLearnerConfig,
) -> TdTrainingSummary {
    let trajectories = group_by_game_id(samples);
    let initial_mse = compute_value_mse(net, samples);
    let mut epoch_stats = Vec::with_capacity(cfg.epochs);

    for epoch in 1..=cfg.epochs {
        let mut total_abs_td = 0.0f64;
        let mut step_count = 0usize;

        for traj in &trajectories {
            if traj.is_empty() {
                continue;
            }
            let len = traj.len();
            // Compute forward predictions from current value head.
            let mut preds = Vec::with_capacity(len);
            let mut hiddens = Vec::with_capacity(len);
            for s in traj {
                let (v, h1) = net.forward_value_cached(&s.board_features);
                preds.push(v);
                hiddens.push(h1);
            }

            // Compute backward-accumulated lambda-returns from terminal target backwards.
            let mut lambda_returns = vec![0.0f32; len];
            let terminal_z = traj[len - 1].value_target;
            lambda_returns[len - 1] = terminal_z;
            for t in (0..len - 1).rev() {
                let next_bootstrap = (1.0 - cfg.lambda) * preds[t + 1] + cfg.lambda * lambda_returns[t + 1];
                // Alternating sides in two-player zero-sum trajectories negate value sign at odd steps
                // when value_target isn't already perspective-flipped; here we blend smoothly toward
                // the sample's explicit terminal perspective `value_target`.
                let sign = -1.0f32;
                let td_boot = cfg.gamma * sign * next_bootstrap;
                lambda_returns[t] = 0.5 * traj[t].value_target + 0.5 * td_boot;
            }

            // Accumulate parameter gradients over trajectory and apply clipped SGD step.
            let mut d_vw1 = vec![0.0f32; BOARD_FEATURE_DIM * VALUE_HIDDEN];
            let mut d_vb1 = vec![0.0f32; VALUE_HIDDEN];
            let mut d_vw2 = vec![0.0f32; VALUE_HIDDEN];
            let mut d_vb2 = 0.0f32;

            for t in 0..len {
                let pred = preds[t];
                let target = lambda_returns[t].clamp(-1.0, 1.0);
                let err = pred - target;
                total_abs_td += f64::from(err.abs());
                step_count += 1;

                let dtanh = 1.0 - pred * pred;
                let delta_out = (err * dtanh).clamp(-cfg.grad_clip, cfg.grad_clip);
                d_vb2 += delta_out;

                let h1 = &hiddens[t];
                let x = &traj[t].board_features;
                for j in 0..VALUE_HIDDEN {
                    d_vw2[j] += delta_out * h1[j];
                    if h1[j] > 0.0 {
                        let d_h = (delta_out * net.vw2[j]).clamp(-cfg.grad_clip, cfg.grad_clip);
                        d_vb1[j] += d_h;
                        for i in 0..BOARD_FEATURE_DIM {
                            d_vw1[i * VALUE_HIDDEN + j] += d_h * x[i];
                        }
                    }
                }
            }

            let inv_len = 1.0 / (len as f32);
            let lr = cfg.learning_rate * inv_len;
            net.vb2 -= lr * d_vb2;
            for j in 0..VALUE_HIDDEN {
                net.vw2[j] -= lr * (d_vw2[j] + cfg.l2_decay * net.vw2[j]);
                net.vb1[j] -= lr * d_vb1[j];
                for i in 0..BOARD_FEATURE_DIM {
                    let idx = i * VALUE_HIDDEN + j;
                    net.vw1[idx] -= lr * (d_vw1[idx] + cfg.l2_decay * net.vw1[idx]);
                }
            }
        }

        let mse = compute_value_mse(net, samples);
        let l2 = compute_value_weight_l2(net);
        epoch_stats.push(TdEpochStat {
            epoch,
            trajectory_count: trajectories.len(),
            mean_td_error: if step_count > 0 {
                total_abs_td / (step_count as f64)
            } else {
                0.0
            },
            value_mse: mse,
            weight_l2_norm: l2,
        });
    }

    net.recompute_hash();
    let final_mse = epoch_stats.last().map_or(initial_mse, |s| s.value_mse);
    TdTrainingSummary {
        initial_mse,
        final_mse,
        epoch_stats,
        updated_weights_sha256: net.weights_sha256.clone(),
    }
}

fn group_by_game_id(samples: &[TrainingSample]) -> Vec<Vec<&TrainingSample>> {
    let mut groups: Vec<Vec<&TrainingSample>> = Vec::new();
    let mut cur_id: Option<usize> = None;
    for s in samples {
        if cur_id != Some(s.game_id) {
            groups.push(vec![s]);
            cur_id = Some(s.game_id);
        } else if let Some(last) = groups.last_mut() {
            last.push(s);
        }
    }
    groups
}

/// Evaluates current value-head MSE against sample `value_target`s.
pub fn compute_value_mse(net: &PolicyValueNet, samples: &[TrainingSample]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum_sq = 0.0f64;
    for s in samples {
        let pred = net.forward_value(&s.board_features);
        let d = f64::from(pred - s.value_target);
        sum_sq += d * d;
    }
    sum_sq / (samples.len() as f64)
}

fn compute_value_weight_l2(net: &PolicyValueNet) -> f64 {
    let mut sum = f64::from(net.vb2 * net.vb2);
    for &w in &net.vw1 {
        sum += f64::from(w * w);
    }
    for &w in &net.vb1 {
        sum += f64::from(w * w);
    }
    for &w in &net.vw2 {
        sum += f64::from(w * w);
    }
    sum.sqrt()
}
