use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Cell, Color, Coord, RuleProfile};
use fivefold_threat::is_legal_stone;

use crate::features::extract_move_features;
use crate::model::PolicyValueNet;

/// Policy prior probability and decomposed score for one legal candidate square.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CandidatePrior {
    pub coord: Coord,
    pub algebraic: String,
    pub raw_logit: f32,
    pub prior_prob: f32,
    pub classical_score: i32,
    pub combined_rank_score: i32,
}

/// Softmax temperature and blending controls for move ordering priors.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PriorConfig {
    pub temperature: f32,
    pub classical_weight: i32,
    pub neural_weight_cp: i32,
    pub max_candidates: usize,
}

impl Default for PriorConfig {
    fn default() -> Self {
        Self {
            temperature: 1.0,
            classical_weight: 1,
            neural_weight_cp: 120,
            max_candidates: 24,
        }
    }
}

/// Scores and ranks legal neighborhood candidate moves on `board` for `to_move` using the
/// learned policy head blended safely with tactical `cell_summary` ordering.
pub fn compute_move_priors(
    board: &mut Board,
    profile: &RuleProfile,
    to_move: Color,
    model: Option<&PolicyValueNet>,
    cfg: PriorConfig,
) -> Vec<CandidatePrior> {
    let n = board.size();
    let masks = board.compute_move_masks();
    let mut coords: Vec<Coord> = if board.stone_count() == 0 {
        vec![Coord::new(n / 2, n / 2)]
    } else if masks.neighborhood_r2.is_empty() {
        let mut all = Vec::new();
        for r in 0..n {
            for c in 0..n {
                let coord = Coord::new(r, c);
                if board.get(coord) == Cell::Empty {
                    all.push(coord);
                }
            }
        }
        all
    } else {
        masks.neighborhood_r2
    };

    coords.retain(|&c| board.get(c) == Cell::Empty && is_legal_stone(board, profile, to_move, c));

    let opp = to_move.opponent();
    let mut items: Vec<(Coord, i32, f32)> = Vec::with_capacity(coords.len());
    for coord in coords {
        let own_s = board.cell_summary(coord, to_move).score.min(100_000) as i32;
        let opp_s = board.cell_summary(coord, opp).score.min(100_000) as i32;
        let classical_score = own_s * 3 + opp_s * 2;
        let logit = match model {
            Some(m) => {
                let feats = extract_move_features(board, profile, to_move, coord);
                m.forward_policy_logit(&feats)
            }
            None => (classical_score as f32) / 500.0,
        };
        items.push((coord, classical_score, logit));
    }

    // Pre-sort by classical tactical dominance and cap pool before softmax normalization.
    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    if cfg.max_candidates > 0 && items.len() > cfg.max_candidates {
        items.truncate(cfg.max_candidates);
    }

    let probs = softmax_logits(&items.iter().map(|i| i.2).collect::<Vec<_>>(), cfg.temperature);

    let mut priors: Vec<CandidatePrior> = items
        .into_iter()
        .zip(probs)
        .map(|((coord, classical_score, raw_logit), prior_prob)| {
            let combined_rank_score = classical_score
                .saturating_mul(cfg.classical_weight)
                .saturating_add((prior_prob * (cfg.neural_weight_cp as f32)) as i32);
            CandidatePrior {
                coord,
                algebraic: coord.to_algebraic(n),
                raw_logit,
                prior_prob,
                classical_score,
                combined_rank_score,
            }
        })
        .collect();

    priors.sort_by(|a, b| {
        b.combined_rank_score
            .cmp(&a.combined_rank_score)
            .then_with(|| a.coord.cmp(&b.coord))
    });
    priors
}

/// Computes numerically stable temperature-scaled softmax probabilities over `logits`.
pub fn softmax_logits(logits: &[f32], temperature: f32) -> Vec<f32> {
    if logits.is_empty() {
        return Vec::new();
    }
    let temp = temperature.max(0.05);
    let max_l = logits
        .iter()
        .copied()
        .fold(f32::NEG_INFINITY, f32::max);
    let mut exps = Vec::with_capacity(logits.len());
    let mut sum = 0.0f32;
    for &l in logits {
        let e = ((l - max_l) / temp).clamp(-30.0, 30.0).exp();
        sum += e;
        exps.push(e);
    }
    if sum <= 0.0 {
        let uni = 1.0 / (logits.len() as f32);
        return vec![uni; logits.len()];
    }
    exps.into_iter().map(|e| e / sum).collect()
}

/// Computes normalized policy entropy in `[0.0, 1.0]` measuring move confidence dispersion.
pub fn normalized_prior_entropy(priors: &[CandidatePrior]) -> f64 {
    if priors.len() <= 1 {
        return 0.0;
    }
    let mut h = 0.0f64;
    for p in priors {
        let prob = f64::from(p.prior_prob);
        if prob > 1e-12 {
            h -= prob * prob.ln();
        }
    }
    h / (priors.len() as f64).ln()
}
