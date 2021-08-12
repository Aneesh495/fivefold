use std::sync::atomic::{AtomicUsize, Ordering};
use rand::{rngs::StdRng, Rng, SeedableRng};
use rayon::prelude::*;

use fivefold_core::{
    Action, Color, GameOutcome, GameState, OpeningPhase, RuleProfile, RuleProfileId, Seat,
};
use fivefold_eval::PolicyValueNet;
use fivefold_search::{choose_engine_action, EngineConfig, EvalMode, SearchLimits};
use fivefold_threat::VcfLimits;
use fivefold_verify::{ArenaSummary, ProfileArenaStats};

/// Configuration for the side-swapped multi-profile match arena.
#[derive(Debug, Clone, Copy)]
pub struct ArenaConfig {
    pub total_games: usize,
    pub seed: u64,
    pub search_depth: usize,
    pub max_nodes_per_move: u64,
    pub time_limit_ms_per_move: u64,
    pub max_plies_per_game: usize,
}

impl Default for ArenaConfig {
    fn default() -> Self {
        Self {
            total_games: 2_000,
            seed: 0x2026_5f1f,
            search_depth: 2,
            max_nodes_per_move: 650,
            time_limit_ms_per_move: 40,
            max_plies_per_game: 64,
        }
    }
}

#[derive(Debug)]
struct SingleMatchResult {
    profile_idx: usize,
    classical_is_seat1: bool,
    winner_seat: Option<Seat>,
    winner_color: Option<Color>,
    plies: usize,
    timeouts: usize,
    illegal_error: Option<String>,
}

/// Runs `config.total_games` (>= 2,000 for acceptance) side- and role-swapped games across core
/// profiles (`freestyle`, `standard-swap2`, `renju-rif`, `renju-rif-soosyrv8`, `9x9-freestyle`),
/// matching Classical vs Learned evaluation at equal node/time budgets.
pub fn run_arena_campaign(net: &PolicyValueNet, config: ArenaConfig) -> ArenaSummary {
    let profiles = vec![
        RuleProfile::from_id(RuleProfileId::Freestyle15),
        RuleProfile::from_id(RuleProfileId::StandardSwap2),
        RuleProfile::from_id(RuleProfileId::RenjuRifDirect),
        RuleProfile::from_id(RuleProfileId::RenjuRifSoosyrv8),
        RuleProfile::from_id(RuleProfileId::SmallFreestyle9),
    ];

    let illegal_counter = AtomicUsize::new(0);
    let results: Vec<SingleMatchResult> = (0..config.total_games)
        .into_par_iter()
        .map(|game_idx| {
            let profile_idx = game_idx % profiles.len();
            let profile = &profiles[profile_idx];
            // Side/role swap: even games put Classical in Seat 1, odd games put Learned in Seat 1.
            let classical_is_seat1 = (game_idx / profiles.len()) % 2 == 0;
            let mut rng = StdRng::seed_from_u64(config.seed ^ (game_idx as u64).wrapping_mul(0x9e37_79b9));

            let mut state = GameState::new(profile.clone()).expect("valid profile");

            // Add 1-2 randomized opening variations in Free profiles so 2,000 matches test diverse
            // positions rather than repeating one deterministic game!
            if matches!(profile.opening_protocol, fivefold_core::OpeningProtocol::Free) {
                let mid = profile.board_size / 2;
                let center = fivefold_core::Coord::new(mid, mid);
                let _ = state.apply_action(Action::PlaceStone { coord: center });
                let legal = state.legal_stone_coords();
                let near: Vec<_> = legal
                    .into_iter()
                    .filter(|c| c.chebyshev_dist(center) <= 2)
                    .collect();
                if !near.is_empty() {
                    let pick = near[rng.gen_range(0..near.len())];
                    let _ = state.apply_action(Action::PlaceStone { coord: pick });
                }
            }

            let mut timeouts = 0usize;
            let mut illegal_error = None;

            for ply in 0..config.max_plies_per_game {
                if state.phase.is_terminal() {
                    break;
                }
                let seat = state.active_seat;
                let use_classical = (seat == Seat::PlayerOne) == classical_is_seat1;
                let eval_mode = if use_classical {
                    EvalMode::ClassicalOnly
                } else {
                    EvalMode::LearnedBlended {
                        net,
                        value_weight: 0.25,
                    }
                };

                let advice = choose_engine_action(
                    &mut state,
                    eval_mode,
                    EngineConfig {
                        search_limits: SearchLimits {
                            max_depth: config.search_depth,
                            max_nodes: config.max_nodes_per_move,
                            time_limit_ms: config.time_limit_ms_per_move,
                            candidate_cap: 10,
                        },
                        vcf_limits: VcfLimits {
                            max_depth: 6,
                            max_nodes: 300,
                            time_limit_ms: 8,
                        },
                        vct_limits: None,
                        seed: config.seed ^ (game_idx as u64) ^ (ply as u64),
                    },
                );

                let Some(adv) = advice else {
                    break;
                };
                if adv.timed_out {
                    timeouts += 1;
                }
                if let Err(e) = state.apply_action(adv.recommended_action) {
                    illegal_counter.fetch_add(1, Ordering::Relaxed);
                    illegal_error = Some(format!("game {game_idx} ply {ply}: illegal move {e}"));
                    break;
                }
            }

            let (winner_seat, winner_color) = match &state.phase {
                OpeningPhase::Finished(GameOutcome::Win {
                    winner_seat,
                    winner_color,
                    ..
                }) => (Some(*winner_seat), Some(*winner_color)),
                _ => (None, None),
            };

            SingleMatchResult {
                profile_idx,
                classical_is_seat1,
                winner_seat,
                winner_color,
                plies: state.history.len(),
                timeouts,
                illegal_error,
            }
        })
        .collect();

    let mut per_profile: Vec<ProfileArenaStats> = profiles
        .iter()
        .map(|p| ProfileArenaStats {
            profile_slug: p.slug.clone(),
            profile_version: p.version.clone(),
            games: 0,
            player_one_wins: 0,
            player_two_wins: 0,
            black_wins: 0,
            white_wins: 0,
            draws: 0,
            classical_wins: 0,
            learned_wins: 0,
            timeouts: 0,
            avg_plies: 0.0,
        })
        .collect();

    let mut plies_sum = vec![0usize; profiles.len()];
    let mut failures = Vec::new();
    let mut total_timeouts = 0usize;

    for r in &results {
        let st = &mut per_profile[r.profile_idx];
        st.games += 1;
        st.timeouts += r.timeouts;
        total_timeouts += r.timeouts;
        plies_sum[r.profile_idx] += r.plies;
        if let Some(err) = &r.illegal_error {
            failures.push(err.clone());
        }
        match (r.winner_seat, r.winner_color) {
            (Some(ws), Some(wc)) => {
                if ws == Seat::PlayerOne {
                    st.player_one_wins += 1;
                } else {
                    st.player_two_wins += 1;
                }
                if wc == Color::Black {
                    st.black_wins += 1;
                } else {
                    st.white_wins += 1;
                }
                let classical_won = (ws == Seat::PlayerOne) == r.classical_is_seat1;
                if classical_won {
                    st.classical_wins += 1;
                } else {
                    st.learned_wins += 1;
                }
            }
            _ => {
                st.draws += 1;
            }
        }
    }

    for (i, st) in per_profile.iter_mut().enumerate() {
        if st.games > 0 {
            st.avg_plies = plies_sum[i] as f64 / st.games as f64;
        }
    }

    ArenaSummary {
        games_attempted: config.total_games,
        games_completed: results.len(),
        illegal_moves_observed: illegal_counter.load(Ordering::Relaxed),
        timeouts_observed: total_timeouts,
        per_profile,
        failures,
    }
}
