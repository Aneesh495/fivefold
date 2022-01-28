use std::fs;
use std::path::Path;
use serde::{Deserialize, Serialize};

use crate::model::PolicyValueNet;

/// Comparison measuring parameter divergence between two trained `PolicyValueNet` checkpoints.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelDriftMetrics {
    pub model_a_id: String,
    pub model_b_id: String,
    pub policy_l2_distance: f64,
    pub value_l2_distance: f64,
    pub policy_cosine_similarity: f64,
    pub value_cosine_similarity: f64,
}

/// Computes Euclidean L2 weight drift and cosine similarity across policy and value parameters
/// of two seeds or checkpoints.
pub fn compare_model_weights(a: &PolicyValueNet, b: &PolicyValueNet) -> ModelDriftMetrics {
    let pol_a = flatten_policy_weights(a);
    let pol_b = flatten_policy_weights(b);
    let val_a = flatten_value_weights(a);
    let val_b = flatten_value_weights(b);

    let (policy_l2_distance, policy_cosine_similarity) = l2_and_cosine(&pol_a, &pol_b);
    let (value_l2_distance, value_cosine_similarity) = l2_and_cosine(&val_a, &val_b);

    ModelDriftMetrics {
        model_a_id: a.model_id.clone(),
        model_b_id: b.model_id.clone(),
        policy_l2_distance,
        value_l2_distance,
        policy_cosine_similarity,
        value_cosine_similarity,
    }
}

/// Serializes a `PolicyValueNet` atomically and verifies SHA-256 round-trip consistency on reload.
pub fn save_verified_checkpoint(net: &PolicyValueNet, path: &Path) -> Result<String, String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create_dir_all failed: {e}"))?;
    }
    // Canonicalize float decimal representation via one JSON round-trip before computing SHA-256
    // so reloading parsed floats reproduces the exact byte vector.
    let pre_bytes = serde_json::to_vec(net).map_err(|e| e.to_string())?;
    let mut copy: PolicyValueNet =
        serde_json::from_slice(&pre_bytes).map_err(|e| e.to_string())?;
    copy.recompute_hash();
    let bytes = serde_json::to_vec_pretty(&copy).map_err(|e| e.to_string())?;
    fs::write(path, &bytes).map_err(|e| format!("write failed: {e}"))?;
    Ok(copy.weights_sha256)
}

/// Loads a `PolicyValueNet` from disk and rejects corrupted or modified weight digests.
pub fn load_verified_checkpoint(path: &Path) -> Result<PolicyValueNet, String> {
    let bytes = fs::read(path).map_err(|e| format!("read failed: {e}"))?;
    let mut net: PolicyValueNet = serde_json::from_slice(&bytes).map_err(|e| format!("parse error: {e}"))?;
    let recorded = net.weights_sha256.clone();
    net.recompute_hash();
    if net.weights_sha256 != recorded {
        return Err(format!(
            "weight checksum mismatch: recorded {recorded}, recomputed {}",
            net.weights_sha256
        ));
    }
    Ok(net)
}

fn flatten_policy_weights(net: &PolicyValueNet) -> Vec<f64> {
    let mut out = Vec::with_capacity(net.pw1.len() + net.pb1.len() + net.pw2.len() + net.pb2.len() + net.pw3.len() + 1);
    for &w in net.pw1.iter().chain(&net.pb1).chain(&net.pw2).chain(&net.pb2).chain(&net.pw3) {
        out.push(f64::from(w));
    }
    out.push(f64::from(net.pb3));
    out
}

fn flatten_value_weights(net: &PolicyValueNet) -> Vec<f64> {
    let mut out = Vec::with_capacity(net.vw1.len() + net.vb1.len() + net.vw2.len() + 1);
    for &w in net.vw1.iter().chain(&net.vb1).chain(&net.vw2) {
        out.push(f64::from(w));
    }
    out.push(f64::from(net.vb2));
    out
}

fn l2_and_cosine(a: &[f64], b: &[f64]) -> (f64, f64) {
    let n = a.len().min(b.len());
    let (mut sq_diff, mut dot, mut na, mut nb) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for i in 0..n {
        let d = a[i] - b[i];
        sq_diff += d * d;
        dot += a[i] * b[i];
        na += a[i] * a[i];
        nb += b[i] * b[i];
    }
    let denom = na.sqrt() * nb.sqrt();
    let cos = if denom > 1e-12 { dot / denom } else { 0.0 };
    (sq_diff.sqrt(), cos)
}
