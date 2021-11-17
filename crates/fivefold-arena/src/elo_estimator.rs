use serde::{Deserialize, Serialize};

use fivefold_verify::ArenaSummary;

/// Bradley-Terry / Elo rating estimate comparing Learned vs Classical across arena matches.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EloComparisonReport {
    pub profile_slug: String,
    pub total_games: usize,
    pub learned_wins: usize,
    pub classical_wins: usize,
    pub draws: usize,
    pub learned_score_rate: f64,
    pub elo_diff_learned_minus_classical: f64,
    pub elo_95ci_halfwidth: f64,
}

/// Computes per-profile and aggregate Elo deltas with 95% normal-approximation CIs from an `ArenaSummary`.
pub fn compute_elo_from_arena(summary: &ArenaSummary) -> Vec<EloComparisonReport> {
    let mut reports = Vec::with_capacity(summary.per_profile.len() + 1);
    let mut agg_l = 0usize;
    let mut agg_c = 0usize;
    let mut agg_d = 0usize;
    let mut agg_g = 0usize;

    for p in &summary.per_profile {
        agg_l += p.learned_wins;
        agg_c += p.classical_wins;
        agg_d += p.draws;
        agg_g += p.games;
        reports.push(elo_row(&p.profile_slug, p.games, p.learned_wins, p.classical_wins, p.draws));
    }
    reports.push(elo_row("ALL_PROFILES", agg_g, agg_l, agg_c, agg_d));
    reports
}

fn elo_row(
    slug: &str,
    games: usize,
    learned_wins: usize,
    classical_wins: usize,
    draws: usize,
) -> EloComparisonReport {
    if games == 0 {
        return EloComparisonReport {
            profile_slug: slug.to_string(),
            total_games: 0,
            learned_wins: 0,
            classical_wins: 0,
            draws: 0,
            learned_score_rate: 0.5,
            elo_diff_learned_minus_classical: 0.0,
            elo_95ci_halfwidth: 0.0,
        };
    }
    let g = games as f64;
    let score = (learned_wins as f64 + 0.5 * (draws as f64)) / g;
    let clamped = score.clamp(0.01, 0.99);
    let elo_diff = -400.0 * ((1.0 / clamped) - 1.0).log10();

    // Variance of trinomial score (1, 0.5, 0) for 95% confidence interval.
    let p_w = learned_wins as f64 / g;
    let p_d = draws as f64 / g;
    let var = (p_w * (1.0 - score).powi(2) + p_d * (0.5 - score).powi(2) + (1.0 - p_w - p_d) * score.powi(2))
        / g;
    let se = var.sqrt();
    let p_hi = (clamped + 1.96 * se).clamp(0.01, 0.99);
    let p_lo = (clamped - 1.96 * se).clamp(0.01, 0.99);
    let elo_hi = -400.0 * ((1.0 / p_hi) - 1.0).log10();
    let elo_lo = -400.0 * ((1.0 / p_lo) - 1.0).log10();

    EloComparisonReport {
        profile_slug: slug.to_string(),
        total_games: games,
        learned_wins,
        classical_wins,
        draws,
        learned_score_rate: score,
        elo_diff_learned_minus_classical: elo_diff,
        elo_95ci_halfwidth: ((elo_hi - elo_lo).abs() / 2.0),
    }
}
