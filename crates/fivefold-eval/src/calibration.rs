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

/** Decomposition of a finite value-score study. Draws may be coded as 1/2,
 * so uncertainty is the empirical outcome variance, not necessarily ȳ(1-ȳ).
 * The within-bin correction is not an approximation or an absolute error. */
#[derive(Debug, Clone, PartialEq)]
pub struct BinnedBrierComponents {
    pub score: f64,
    pub reliability: f64,
    pub resolution: f64,
    pub uncertainty: f64,
    pub within_bin_variance: f64,
    pub within_bin_covariance: f64,
}

impl BinnedBrierComponents {
    pub fn reconstructed_score(&self) -> f64 {
        self.reliability - self.resolution + self.uncertainty
            + self.within_bin_variance - 2.0 * self.within_bin_covariance
    }
}

/// Offline diagnostic for fictional board value estimates and outcomes.
/// Returns None for empty, invalid, or mismatched inputs. This does not modify
/// a learned model or choose a move. Bin edges are half-open, with 1 in the last.
pub fn binned_brier_components(
    forecasts: &[f64], outcomes: &[f64], bins: usize,
) -> Option<BinnedBrierComponents> {
    if forecasts.is_empty() || forecasts.len() != outcomes.len() || bins < 2
        || forecasts.iter().chain(outcomes).any(|v| !(0.0..=1.0).contains(v))
    {
        return None;
    }
    // Occupied bins only: a large requested resolution must not allocate a
    // vector of empty bins.
    let n = forecasts.len() as f64;
    let average = outcomes.iter().sum::<f64>() / n;
    let key = |p: f64| ((p * bins as f64).floor() as usize).min(bins - 1);
    let mut groups = std::collections::BTreeMap::<usize, Vec<(f64, f64)>>::new();
    for (&p, &y) in forecasts.iter().zip(outcomes) {
        groups.entry(key(p)).or_default().push((p, y));
    }
    let mut result = BinnedBrierComponents {
        score: forecasts.iter().zip(outcomes).map(|(p,y)| (p-y).powi(2)).sum::<f64>() / n,
        reliability: 0.0, resolution: 0.0,
        uncertainty: outcomes.iter().map(|y| (y-average).powi(2)).sum::<f64>() / n,
        within_bin_variance: 0.0, within_bin_covariance: 0.0,
    };
    for group in groups.values() {
        let k = group.len() as f64;
        let pbar = group.iter().map(|r| r.0).sum::<f64>() / k;
        let ybar = group.iter().map(|r| r.1).sum::<f64>() / k;
        result.reliability += k/n*(pbar-ybar).powi(2);
        result.resolution += k/n*(ybar-average).powi(2);
        for &(p,y) in group {
            result.within_bin_variance += (p-pbar).powi(2)/n;
            result.within_bin_covariance += (p-pbar)*(y-ybar)/n;
        }
    }
    Some(result)
}

#[cfg(test)]
mod brier_decomposition_tests {
    use super::*;
    #[test]
    fn coarse_bins_have_signed_correction_and_draws_use_variance() {
        let forecasts = [0.0, 0.0, 0.0, 0.25];
        for (labels, correction) in [
            ([0.0,0.0,0.0,0.0],3.0/256.0),
            ([0.0,0.0,0.0,1.0],-21.0/256.0),
            ([0.5,0.0,1.0,0.5],3.0/256.0),
        ] {
            let r=binned_brier_components(&forecasts,&labels,2).unwrap();
            assert!((r.score-r.reconstructed_score()).abs()<1e-14);
            if labels[0] != 0.5 {
                assert!((r.within_bin_variance - 2.0*r.within_bin_covariance-correction).abs()<1e-14);
            } else {
                assert_eq!(r.uncertainty,0.125);
            }
        }
        assert!(binned_brier_components(&[f64::NAN],&[0.0],2).is_none());
        assert!(binned_brier_components(&[0.1],&[],2).is_none());
        assert!(binned_brier_components(&[],&[],2).is_none());
    }
    #[test]
    fn exhaustive_synthetic_binary_histories_match_independent_direct_score() {
        for code in 0..10_000usize {
            let mut digits=code;
            let mut p=[0.0;4];
            let mut y=[0.0;4];
            let mut integer_sum=0usize;
            for i in 0..4 {
                let v=digits%10; digits/=10;
                p[i]=(v/2) as f64/4.0;
                y[i]=(v%2) as f64;
                integer_sum+=((v/2) as isize-4*(v%2) as isize).pow(2) as usize;
            }
            let r=binned_brier_components(&p,&y,2).unwrap();
            assert!((r.reconstructed_score()-integer_sum as f64/64.0).abs()<1e-14);
        }
    }
}
