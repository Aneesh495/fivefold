use rand::{rngs::StdRng, Rng, SeedableRng};
use serde::{Deserialize, Serialize};

use fivefold_core::{Action, Cell, Color, Coord, GameOutcome, GameState, OpeningPhase, RuleProfile, RuleProfileId};
use fivefold_threat::is_legal_stone;

use crate::classical::evaluate_classical;
use crate::features::{extract_board_features, extract_move_features};
use crate::trainer::TrainingSample;

/// Mixed-profile curriculum configuration controlling self-play sample diversity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurriculumSchedule {
    pub games_per_profile: usize,
    pub max_plies_per_game: usize,
    pub temperature_plies: usize,
    pub exploration_epsilon: f64,
    pub seed: u64,
}

impl Default for CurriculumSchedule {
    fn default() -> Self {
        Self {
            games_per_profile: 4,
            max_plies_per_game: 30,
            temperature_plies: 8,
            exploration_epsilon: 0.22,
            seed: 0x2026_c012,
        }
    }
}

/// Summary statistics recorded across generated mixed-profile curriculum episodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurriculumGenStats {
    pub total_games: usize,
    pub train_samples: usize,
    pub holdout_samples: usize,
    pub decisive_games: usize,
    pub renju_games: usize,
    pub swap2_games: usize,
}

/// Generates a diverse leakage-free dataset covering Freestyle, Swap2, Soosyrv-8, and 9x9 Exact-5
/// games with opening variety and annealed exploration noise.
pub fn generate_mixed_profile_curriculum(
    cfg: &CurriculumSchedule,
) -> (Vec<TrainingSample>, Vec<TrainingSample>, CurriculumGenStats) {
    let profile_ids = [
        RuleProfileId::Freestyle15,
        RuleProfileId::StandardSwap2,
        RuleProfileId::RenjuRifDirect,
        RuleProfileId::SmallExact5_9,
    ];
    let mut rng = StdRng::seed_from_u64(cfg.seed);
    let mut train = Vec::new();
    let mut holdout = Vec::new();
    let mut decisive_games = 0usize;
    let mut renju_games = 0usize;
    let mut swap2_games = 0usize;
    let mut global_gid = 10_000usize;

    let total_games = profile_ids.len() * cfg.games_per_profile;
    for &pid in &profile_ids {
        let profile = RuleProfile::from_id(pid);
        for _g in 0..cfg.games_per_profile {
            global_gid += 1;
            let is_holdout = global_gid % 5 == 0;
            if pid == RuleProfileId::RenjuRifDirect {
                renju_games += 1;
            }
            if pid == RuleProfileId::StandardSwap2 {
                swap2_games += 1;
            }

            let mut gs = GameState::new(profile.clone()).unwrap();
            let n = profile.board_size;
            let mut ep_samples: Vec<(TrainingSample, Color)> = Vec::new();

            for ply in 0..cfg.max_plies_per_game {
                if matches!(gs.phase, OpeningPhase::Finished(_)) {
                    break;
                }
                let Some(to_move) = gs.to_move_color else {
                    let dec = if rng.gen_bool(0.5) {
                        fivefold_core::SwapDecision::TakeBlack
                    } else {
                        fivefold_core::SwapDecision::TakeWhite
                    };
                    let _ = gs.apply_action(Action::SwapChoice { decision: dec });
                    continue;
                };

                let masks = gs.board.compute_move_masks();
                let mut cands: Vec<Coord> = if gs.board.stone_count() == 0 {
                    vec![Coord::new(n / 2, n / 2)]
                } else if masks.neighborhood_r2.is_empty() {
                    let mut all = Vec::new();
                    for r in 0..n {
                        for c in 0..n {
                            let coord = Coord::new(r, c);
                            if gs.board.get(coord) == Cell::Empty {
                                all.push(coord);
                            }
                        }
                    }
                    all
                } else {
                    masks.neighborhood_r2
                };

                cands.retain(|&c| {
                    gs.board.get(c) == Cell::Empty && is_legal_stone(&mut gs.board, &profile, to_move, c)
                });
                if cands.is_empty() {
                    break;
                }

                let mut scored: Vec<(Coord, i32)> = cands
                    .into_iter()
                    .map(|c| {
                        let s = gs.board.cell_summary(c, to_move).score as i32 * 2
                            + gs.board.cell_summary(c, to_move.opponent()).score as i32;
                        (c, s)
                    })
                    .collect();
                scored.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                scored.truncate(12);

                let explore = ply < cfg.temperature_plies && rng.gen_bool(cfg.exploration_epsilon.clamp(0.0, 1.0));
                let chosen_idx = if explore && scored.len() > 1 {
                    rng.gen_range(0..scored.len().min(4))
                } else {
                    0
                };
                let chosen_coord = scored[chosen_idx].0;

                if matches!(gs.phase, OpeningPhase::NormalPlay) {
                    let bf = extract_board_features(&gs.board, &profile, to_move);
                    let cl = evaluate_classical(&mut gs.board, &profile, to_move);
                    let c_feats: Vec<_> = scored
                        .iter()
                        .map(|&(c, _)| extract_move_features(&gs.board, &profile, to_move, c))
                        .collect();
                    let c_scores: Vec<i32> = scored.iter().map(|&(_, s)| s).collect();
                    ep_samples.push((
                        TrainingSample {
                            game_id: global_gid,
                            board_features: bf,
                            candidate_features: c_feats,
                            candidate_classical_scores: c_scores,
                            chosen_index: chosen_idx,
                            classical_best_index: 0,
                            value_target: 0.0,
                            classical_eval_norm: (cl.total_cp as f32 / 1500.0).clamp(-0.98, 0.98),
                        },
                        to_move,
                    ));
                }

                if gs.apply_action(Action::PlaceStone { coord: chosen_coord }).is_err() {
                    break;
                }
            }

            let terminal_winner = match &gs.phase {
                OpeningPhase::Finished(GameOutcome::Win { winner_color, .. }) => {
                    decisive_games += 1;
                    Some(*winner_color)
                }
                _ => None,
            };

            let target_vec = if is_holdout { &mut holdout } else { &mut train };
            for (mut s, mover) in ep_samples {
                s.value_target = match terminal_winner {
                    Some(w) if w == mover => 1.0,
                    Some(_) => -1.0,
                    None => s.classical_eval_norm,
                };
                target_vec.push(s);
            }
        }
    }

    let stats = CurriculumGenStats {
        total_games,
        train_samples: train.len(),
        holdout_samples: holdout.len(),
        decisive_games,
        renju_games,
        swap2_games,
    };
    (train, holdout, stats)
}
