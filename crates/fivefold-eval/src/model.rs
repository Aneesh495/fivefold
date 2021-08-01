use rand::{rngs::StdRng, Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::features::{BOARD_FEATURE_DIM, MOVE_FEATURE_DIM};

pub const POLICY_HIDDEN_1: usize = 32;
pub const POLICY_HIDDEN_2: usize = 16;
pub const VALUE_HIDDEN: usize = 32;

/// Metrics recorded after a single training epoch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrainEpochMetrics {
    pub epoch: usize,
    pub policy_loss: f64,
    pub value_loss: f64,
    pub train_top1_acc: f64,
    pub train_top3_acc: f64,
    pub grad_norm: f64,
}

/// Metrics measured on a locked held-out split with zero game-ID overlap.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HoldoutEvalMetrics {
    pub holdout_samples: usize,
    pub policy_cross_entropy: f64,
    pub policy_top1_acc: f64,
    pub policy_top3_acc: f64,
    pub value_mse: f64,
    pub classical_baseline_top1_acc: f64,
    pub classical_baseline_value_mse: f64,
}

/// Pure-Rust Policy-Value MLP with explicit weight serialization and provenance metadata.
///
/// Used exclusively for move ordering and optional soft evaluation blending. Never certifies
/// proofs or performs unsafe pruning.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PolicyValueNet {
    pub schema_version: String,
    pub model_id: String,
    pub seed: u64,
    pub dataset_sha256: String,
    pub train_games: usize,
    pub holdout_games: usize,
    pub epochs: usize,
    pub learning_rate: f64,
    // Policy head: MOVE_FEATURE_DIM -> 32 -> 16 -> 1
    pub pw1: Vec<f32>,
    pub pb1: Vec<f32>,
    pub pw2: Vec<f32>,
    pub pb2: Vec<f32>,
    pub pw3: Vec<f32>,
    pub pb3: f32,
    // Value head: BOARD_FEATURE_DIM -> 32 -> 1
    pub vw1: Vec<f32>,
    pub vb1: Vec<f32>,
    pub vw2: Vec<f32>,
    pub vb2: f32,
    pub training_log: Vec<TrainEpochMetrics>,
    pub holdout_metrics: HoldoutEvalMetrics,
    pub weights_sha256: String,
}

impl PolicyValueNet {
    /// Initializes a fresh network using He/Xavier initialization from `seed`.
    pub fn init_seeded(model_id: impl Into<String>, seed: u64, learning_rate: f64) -> Self {
        let mut rng = StdRng::seed_from_u64(seed);
        let p_scale1 = (2.0 / MOVE_FEATURE_DIM as f32).sqrt();
        let p_scale2 = (2.0 / POLICY_HIDDEN_1 as f32).sqrt();
        let p_scale3 = (1.0 / POLICY_HIDDEN_2 as f32).sqrt();
        let v_scale1 = (2.0 / BOARD_FEATURE_DIM as f32).sqrt();
        let v_scale2 = (1.0 / VALUE_HIDDEN as f32).sqrt();

        let mut init_vec = |len: usize, scale: f32| -> Vec<f32> {
            (0..len).map(|_| rng.gen_range(-scale..scale)).collect()
        };

        let mut net = Self {
            schema_version: "fivefold-policy-value-v1".to_string(),
            model_id: model_id.into(),
            seed,
            dataset_sha256: String::new(),
            train_games: 0,
            holdout_games: 0,
            epochs: 0,
            learning_rate,
            pw1: init_vec(MOVE_FEATURE_DIM * POLICY_HIDDEN_1, p_scale1),
            pb1: vec![0.0; POLICY_HIDDEN_1],
            pw2: init_vec(POLICY_HIDDEN_1 * POLICY_HIDDEN_2, p_scale2),
            pb2: vec![0.0; POLICY_HIDDEN_2],
            pw3: init_vec(POLICY_HIDDEN_2, p_scale3),
            pb3: 0.0,
            vw1: init_vec(BOARD_FEATURE_DIM * VALUE_HIDDEN, v_scale1),
            vb1: vec![0.0; VALUE_HIDDEN],
            vw2: init_vec(VALUE_HIDDEN, v_scale2),
            vb2: 0.0,
            training_log: Vec::new(),
            holdout_metrics: HoldoutEvalMetrics {
                holdout_samples: 0,
                policy_cross_entropy: 0.0,
                policy_top1_acc: 0.0,
                policy_top3_acc: 0.0,
                value_mse: 0.0,
                classical_baseline_top1_acc: 0.0,
                classical_baseline_value_mse: 0.0,
            },
            weights_sha256: String::new(),
        };
        net.recompute_hash();
        net
    }

    pub fn recompute_hash(&mut self) {
        self.weights_sha256.clear();
        let bytes = serde_json::to_vec(self).unwrap_or_default();
        let mut h = Sha256::new();
        h.update(&bytes);
        self.weights_sha256 = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    }

    /// Evaluates candidate move logit in-place without heap allocations.
    pub fn forward_policy_logit(&self, x: &[f32; MOVE_FEATURE_DIM]) -> f32 {
        let mut h1 = [0.0f32; POLICY_HIDDEN_1];
        for j in 0..POLICY_HIDDEN_1 {
            let mut sum = self.pb1[j];
            for i in 0..MOVE_FEATURE_DIM {
                sum += x[i] * self.pw1[i * POLICY_HIDDEN_1 + j];
            }
            h1[j] = sum.max(0.0);
        }
        let mut h2 = [0.0f32; POLICY_HIDDEN_2];
        for j in 0..POLICY_HIDDEN_2 {
            let mut sum = self.pb2[j];
            for i in 0..POLICY_HIDDEN_1 {
                sum += h1[i] * self.pw2[i * POLICY_HIDDEN_2 + j];
            }
            h2[j] = sum.max(0.0);
        }
        let mut out = self.pb3;
        for i in 0..POLICY_HIDDEN_2 {
            out += h2[i] * self.pw3[i];
        }
        out
    }

    /// Evaluates global board position value in `[-1.0, 1.0]` (`+1` = strong win for `to_move`).
    pub fn forward_value(&self, x: &[f32; BOARD_FEATURE_DIM]) -> f32 {
        let mut h1 = [0.0f32; VALUE_HIDDEN];
        for j in 0..VALUE_HIDDEN {
            let mut sum = self.vb1[j];
            for i in 0..BOARD_FEATURE_DIM {
                sum += x[i] * self.vw1[i * VALUE_HIDDEN + j];
            }
            h1[j] = sum.max(0.0);
        }
        let mut out = self.vb2;
        for i in 0..VALUE_HIDDEN {
            out += h1[i] * self.vw2[i];
        }
        out.tanh()
    }

    /// Forward pass storing intermediate activations for exact backpropagation.
    pub(crate) fn forward_policy_cached(
        &self,
        x: &[f32; MOVE_FEATURE_DIM],
    ) -> (f32, [f32; POLICY_HIDDEN_1], [f32; POLICY_HIDDEN_2]) {
        let mut h1 = [0.0f32; POLICY_HIDDEN_1];
        for j in 0..POLICY_HIDDEN_1 {
            let mut sum = self.pb1[j];
            for i in 0..MOVE_FEATURE_DIM {
                sum += x[i] * self.pw1[i * POLICY_HIDDEN_1 + j];
            }
            h1[j] = sum.max(0.0);
        }
        let mut h2 = [0.0f32; POLICY_HIDDEN_2];
        for j in 0..POLICY_HIDDEN_2 {
            let mut sum = self.pb2[j];
            for i in 0..POLICY_HIDDEN_1 {
                sum += h1[i] * self.pw2[i * POLICY_HIDDEN_2 + j];
            }
            h2[j] = sum.max(0.0);
        }
        let mut out = self.pb3;
        for i in 0..POLICY_HIDDEN_2 {
            out += h2[i] * self.pw3[i];
        }
        (out, h1, h2)
    }

    pub(crate) fn forward_value_cached(&self, x: &[f32; BOARD_FEATURE_DIM]) -> (f32, [f32; VALUE_HIDDEN]) {
        let mut h1 = [0.0f32; VALUE_HIDDEN];
        for j in 0..VALUE_HIDDEN {
            let mut sum = self.vb1[j];
            for i in 0..BOARD_FEATURE_DIM {
                sum += x[i] * self.vw1[i * VALUE_HIDDEN + j];
            }
            h1[j] = sum.max(0.0);
        }
        let mut out = self.vb2;
        for i in 0..VALUE_HIDDEN {
            out += h1[i] * self.vw2[i];
        }
        (out.tanh(), h1)
    }
}
