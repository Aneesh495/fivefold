use serde::{Deserialize, Serialize};

use fivefold_verify::ArenaSummary;

use crate::elo_estimator::{compute_elo_from_arena, EloComparisonReport};

/// Markdown, CSV, and JSON statistical rollup generated from a completed `ArenaSummary`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArenaRollupReport {
    pub games_attempted: usize,
    pub games_completed: usize,
    pub timeouts_observed: usize,
    pub illegal_moves_observed: usize,
    pub elo_rows: Vec<EloComparisonReport>,
    pub per_profile_markdown: String,
    pub csv_table: String,
}

/// Formats `summary` alongside Elo/SPRT confidence intervals into reusable CSV + Markdown tables.
pub fn build_arena_rollup_report(summary: &ArenaSummary) -> ArenaRollupReport {
    let elo_rows = compute_elo_from_arena(summary);
    let overall = elo_rows.last().cloned().unwrap_or(EloComparisonReport {
        profile_slug: "ALL_PROFILES".to_string(),
        total_games: summary.games_completed,
        learned_wins: 0,
        classical_wins: 0,
        draws: 0,
        learned_score_rate: 0.5,
        elo_diff_learned_minus_classical: 0.0,
        elo_95ci_halfwidth: 0.0,
    });

    let mut md = String::new();
    md.push_str("# Fivefold Arena Match Rollup\n\n");
    md.push_str(&format!(
        "- Side-Swapped Games Completed: `{}/{}` (Timeouts: `{}`, Illegal Violations: `{}`)\n",
        summary.games_completed,
        summary.games_attempted,
        summary.timeouts_observed,
        summary.illegal_moves_observed
    ));
    md.push_str(&format!(
        "- Learned vs Classical: `{}`W / `{}`D / `{}`L | Score: `{:.1}%` | Delta Elo: `{:+.1}` +/- `{:.1}`\n\n",
        overall.learned_wins,
        overall.draws,
        overall.classical_wins,
        overall.learned_score_rate * 100.0,
        overall.elo_diff_learned_minus_classical,
        overall.elo_95ci_halfwidth
    ));

    md.push_str("| Profile | Games | Learned W | Draws | Classical W | Timeouts | Avg Plies |\n");
    md.push_str("|---|---:|---:|---:|---:|---:|---:|\n");

    let mut csv =
        String::from("profile,games,learned_wins,draws,classical_wins,timeouts,avg_plies\n");
    for p in &summary.per_profile {
        md.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {:.1} |\n",
            p.profile_slug, p.games, p.learned_wins, p.draws, p.classical_wins, p.timeouts, p.avg_plies
        ));
        csv.push_str(&format!(
            "{},{},{},{},{},{},{:.2}\n",
            p.profile_slug, p.games, p.learned_wins, p.draws, p.classical_wins, p.timeouts, p.avg_plies
        ));
    }

    ArenaRollupReport {
        games_attempted: summary.games_attempted,
        games_completed: summary.games_completed,
        timeouts_observed: summary.timeouts_observed,
        illegal_moves_observed: summary.illegal_moves_observed,
        elo_rows,
        per_profile_markdown: md,
        csv_table: csv,
    }
}
