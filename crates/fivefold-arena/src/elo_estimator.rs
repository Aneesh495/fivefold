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


/// Comparison of two separately collected arena campaigns. This is a
/// composition diagnostic, not an Elo estimate or a significance test.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileMixComparison {
    pub shared_profiles: usize,
    pub pooled_score_a: f64,
    pub pooled_score_b: f64,
    pub equal_profile_score_a: f64,
    pub equal_profile_score_b: f64,
    pub unanimous_strict_direction: Option<i8>,
    pub pooled_direction: i8,
    pub composition_reversal: bool,
}

type ProfileKey = (String, String);
type ScoreCounts = (u128, u128);

fn profile_counts(summary: &ArenaSummary) -> Option<std::collections::BTreeMap<ProfileKey, ScoreCounts>> {
    let mut profiles = std::collections::BTreeMap::new();
    let mut completed = 0usize;
    for row in &summary.per_profile {
        let total = row.learned_wins.checked_add(row.classical_wins)?.checked_add(row.draws)?;
        if row.games == 0 || total != row.games || row.profile_slug.is_empty() || row.profile_version.is_empty() {
            return None;
        }
        completed = completed.checked_add(row.games)?;
        let points = (row.learned_wins as u128) * 2 + row.draws as u128;
        let denominator = (row.games as u128) * 2;
        if profiles.insert((row.profile_slug.clone(), row.profile_version.clone()), (points, denominator)).is_some() {
            return None;
        }
    }
    if profiles.is_empty() || completed != summary.games_completed || completed > summary.games_attempted {
        return None;
    }
    Some(profiles)
}

fn compare_score(a: ScoreCounts, b: ScoreCounts) -> Option<i8> {
    use std::cmp::Ordering;
    let left = a.0.checked_mul(b.1)?;
    let right = b.0.checked_mul(a.1)?;
    Some(match left.cmp(&right) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    })
}

/// Equal-profile standardization across complete shared profile versions.
/// A draw contributes exactly half a point using doubled integer counts.
/// Missing support, malformed completion counts or unrepresentable exact
/// cross-products return None rather than silently extrapolating.
pub fn compare_arena_profile_mix(
    a: &ArenaSummary,
    b: &ArenaSummary,
) -> Option<ProfileMixComparison> {
    let a = profile_counts(a)?;
    let b = profile_counts(b)?;
    if a.keys().ne(b.keys()) {
        return None;
    }
    let (mut ap, mut an, mut bp, mut bn) = (0u128, 0u128, 0u128, 0u128);
    let (mut sum_a, mut sum_b) = (0.0, 0.0);
    let mut direction = None;
    let mut unanimous = true;
    for (key, &aa) in &a {
        let bb = *b.get(key)?;
        let sign = compare_score(aa, bb)?;
        if sign == 0 || direction.is_some_and(|d| d != sign) {
            unanimous = false;
        }
        direction = Some(sign);
        ap = ap.checked_add(aa.0)?;
        an = an.checked_add(aa.1)?;
        bp = bp.checked_add(bb.0)?;
        bn = bn.checked_add(bb.1)?;
        sum_a += aa.0 as f64 / aa.1 as f64;
        sum_b += bb.0 as f64 / bb.1 as f64;
    }
    let pooled = compare_score((ap, an), (bp, bn))?;
    let strict = if unanimous { direction } else { None };
    Some(ProfileMixComparison {
        shared_profiles: a.len(),
        pooled_score_a: ap as f64 / an as f64,
        pooled_score_b: bp as f64 / bn as f64,
        equal_profile_score_a: sum_a / a.len() as f64,
        equal_profile_score_b: sum_b / a.len() as f64,
        unanimous_strict_direction: strict,
        pooled_direction: pooled,
        composition_reversal: strict.is_some_and(|d| pooled == -d),
    })
}

#[cfg(test)]
mod composition_tests {
    use super::*;
    use fivefold_verify::ProfileArenaStats;

    fn row(slug: &str, wins: usize, draws: usize, games: usize) -> ProfileArenaStats {
        ProfileArenaStats {
            profile_slug: slug.into(), profile_version: "v1".into(), games,
            player_one_wins: 0, player_two_wins: 0, black_wins: 0, white_wins: 0,
            draws, classical_wins: games - wins - draws, learned_wins: wins,
            timeouts: 0, avg_plies: 0.0,
        }
    }

    fn summary(rows: Vec<ProfileArenaStats>) -> ArenaSummary {
        let games = rows.iter().map(|r| r.games).sum();
        ArenaSummary { games_attempted: games, games_completed: games, illegal_moves_observed: 0,
            timeouts_observed: 0, per_profile: rows, failures: vec![] }
    }

    #[test]
    fn uneven_profile_mix_can_reverse_every_within_profile_game_score() {
        // A has a lower score in both profiles (.1 < .2, .7 < .8)
        // but it plays far more games in the profile with high scores.
        let a = summary(vec![row("low", 0, 2, 10), row("high", 60, 6, 90)]);
        let b = summary(vec![row("low", 18, 0, 90), row("high", 8, 0, 10)]);
        let result = compare_arena_profile_mix(&a, &b).unwrap();
        assert_eq!(result.unanimous_strict_direction, Some(-1));
        assert_eq!(result.pooled_direction, 1);
        assert!(result.composition_reversal);
        assert!((result.equal_profile_score_a - 0.4).abs() < 1e-14);
        assert!((result.equal_profile_score_b - 0.5).abs() < 1e-14);
        let reversed = summary(vec![row("high", 8, 0, 10), row("low", 18, 0, 90)]);
        assert_eq!(result, compare_arena_profile_mix(&a, &reversed).unwrap());
        let balanced = summary(vec![row("low", 2, 0, 10), row("high", 72, 0, 90)]);
        assert!(!compare_arena_profile_mix(&a, &balanced).unwrap().composition_reversal);
        assert!(compare_arena_profile_mix(&a, &summary(vec![row("low", 2, 0, 10)])).is_none());
        let mut invalid = b;
        invalid.per_profile[0].profile_version = "v2".into();
        assert!(compare_arena_profile_mix(&a, &invalid).is_none());
    }
}


/// Exact attainable score interval for a planned campaign. All values are
/// doubled points; dividing each endpoint by denominator gives the score
/// rate. A genuine draw earns one point; an unverified outcome is unknown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaScoreBounds {
    pub lower_points: u128,
    pub upper_points: u128,
    pub denominator: u128,
    pub confirmed_games: usize,
    pub unknown_games: usize,
}

/// Only pass independently confirmed terminal draws. Legacy ArenaSummary
/// draw counts also include unfinished games, so using those as confirmed
/// draws without verification would be invalid. No Elo or confidence claim.
pub fn arena_score_bounds(summary: &ArenaSummary, confirmed_draws: usize) -> Option<ArenaScoreBounds> {
    if summary.games_attempted == 0 || summary.illegal_moves_observed > summary.games_attempted {
        return None;
    }
    let (mut wins, mut losses, mut draws, mut completed) = (0usize, 0usize, 0usize, 0usize);
    let mut seen = std::collections::BTreeSet::new();
    for row in &summary.per_profile {
        if row.profile_slug.is_empty() || row.profile_version.is_empty()
            || !seen.insert((&row.profile_slug, &row.profile_version))
            || row.learned_wins.checked_add(row.classical_wins)?.checked_add(row.draws)? != row.games
        {
            return None;
        }
        wins = wins.checked_add(row.learned_wins)?;
        losses = losses.checked_add(row.classical_wins)?;
        draws = draws.checked_add(row.draws)?;
        completed = completed.checked_add(row.games)?;
    }
    if completed != summary.games_completed || completed > summary.games_attempted || confirmed_draws > draws {
        return None;
    }
    let known = wins.checked_add(losses)?.checked_add(confirmed_draws)?;
    let unknown = summary.games_attempted.checked_sub(known)?;
    if summary.illegal_moves_observed > unknown {
        return None;
    }
    let lower_points = (wins as u128).checked_mul(2)?.checked_add(confirmed_draws as u128)?;
    Some(ArenaScoreBounds {
        lower_points,
        upper_points: lower_points.checked_add((unknown as u128).checked_mul(2)?)?,
        denominator: (summary.games_attempted as u128).checked_mul(2)?,
        confirmed_games: known,
        unknown_games: unknown,
    })
}

#[cfg(test)]
mod score_bounds_tests {
    use super::*;
    use fivefold_verify::ProfileArenaStats;

    #[test]
    fn unverified_draws_and_absent_records_are_not_forced_half_points() {
        let row = ProfileArenaStats {
            profile_slug: "freestyle".into(), profile_version: "v1".into(), games: 4,
            player_one_wins: 0, player_two_wins: 0, black_wins: 0, white_wins: 0,
            draws: 2, classical_wins: 1, learned_wins: 1, timeouts: 0, avg_plies: 0.0,
        };
        let mut s = ArenaSummary { games_attempted: 5, games_completed: 4,
            illegal_moves_observed: 0, timeouts_observed: 0, per_profile: vec![row], failures: vec![] };
        let r = arena_score_bounds(&s, 1).unwrap();
        let outcomes: Vec<u128> = (0..=2).flat_map(|x| (0..=2).map(move |y| 3+x+y)).collect();
        assert_eq!(r.lower_points, *outcomes.iter().min().unwrap());
        assert_eq!(r.upper_points, *outcomes.iter().max().unwrap());
        assert_eq!((r.denominator, r.confirmed_games, r.unknown_games), (10, 3, 2));
        assert!(arena_score_bounds(&s, 3).is_none());
        s.games_attempted = 4;
        let full = arena_score_bounds(&s, 2).unwrap();
        assert_eq!((full.lower_points,full.upper_points,full.denominator), (4,4,8));
        s.games_completed = 3;
        assert!(arena_score_bounds(&s, 2).is_none());
    }
}
