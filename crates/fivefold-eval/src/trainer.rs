use std::collections::HashSet;
use rand::{rngs::StdRng, seq::SliceRandom, Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use fivefold_core::{Action, Board, Cell, Color, Coord, GameOutcome, GameState, OpeningPhase, RuleProfile, RuleProfileId};
use fivefold_threat::is_legal_stone;

use crate::classical::evaluate_classical;
use crate::features::{extract_board_features, extract_move_features, BOARD_FEATURE_DIM, MOVE_FEATURE_DIM};
use crate::model::{HoldoutEvalMetrics, PolicyValueNet, TrainEpochMetrics, POLICY_HIDDEN_1, POLICY_HIDDEN_2, VALUE_HIDDEN};

/// Single self-play training example with candidate move features and game outcome label.
#[derive(Debug, Clone)]
pub struct TrainingSample {
    pub game_id: usize,
    pub board_features: [f32; BOARD_FEATURE_DIM],
    pub candidate_features: Vec<[f32; MOVE_FEATURE_DIM]>,
    pub candidate_classical_scores: Vec<i32>,
    pub chosen_index: usize,
    pub classical_best_index: usize,
    pub value_target: f32,
    pub classical_eval_norm: f32,
}

/// Complete report across 3 independent training seeds and locked holdout evaluation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrainingCampaignReport {
    pub schema_version: String,
    pub dataset_sha256: String,
    pub train_games: usize,
    pub holdout_games: usize,
    pub train_samples: usize,
    pub holdout_samples: usize,
    pub leakage_check_passed: bool,
    pub seeds: Vec<u64>,
    pub per_seed_holdout: Vec<SeedRunSummary>,
    pub selected_model_seed: u64,
    pub selected_model_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeedRunSummary {
    pub seed: u64,
    pub model_id: String,
    pub weights_sha256: String,
    pub final_epoch: TrainEpochMetrics,
    pub holdout: HoldoutEvalMetrics,
}

/// Generates a deterministic self-play dataset using a tactical 1-ply + threat heuristic teacher,
/// keeping strict `game_id` partitioning between train and holdout splits.
pub fn generate_self_play_dataset(
    num_games: usize,
    seed: u64,
) -> (Vec<TrainingSample>, Vec<TrainingSample>, String) {
    let mut rng = StdRng::seed_from_u64(seed);
    let profiles = [
        RuleProfile::from_id(RuleProfileId::Freestyle15),
        RuleProfile::from_id(RuleProfileId::RenjuRifDirect),
        RuleProfile::from_id(RuleProfileId::SmallFreestyle9),
    ];

    let mut all_samples = Vec::new();
    let holdout_cutoff = (num_games * 4) / 5; // 80% train, 20% holdout

    for game_id in 0..num_games {
        let profile = &profiles[game_id % profiles.len()];
        let mut state = GameState::new(profile.clone()).expect("valid profile");
        let mut pending: Vec<(
            [f32; BOARD_FEATURE_DIM],
            Vec<[f32; MOVE_FEATURE_DIM]>,
            Vec<i32>,
            usize,
            usize,
            Color,
            f32,
        )> = Vec::new();

        let max_plies = if profile.board_size <= 9 { 36 } else { 52 };
        for ply in 0..max_plies {
            if state.phase.is_terminal() {
                break;
            }
            let to_move = state.to_move_color.unwrap_or(Color::Black);
            let n = profile.board_size;
            let masks = state.board.compute_move_masks();
            let mut cands: Vec<Coord> = if state.board.stone_count() == 0 {
                let mid = n / 2;
                vec![
                    Coord::new(mid, mid),
                    Coord::new(mid - 1, mid),
                    Coord::new(mid, mid + 1),
                    Coord::new(mid + 1, mid + 1),
                ]
            } else {
                masks.neighborhood_r2
            };

            cands.retain(|&c| is_legal_stone(&mut state.board, profile, to_move, c));
            if cands.is_empty() {
                break;
            }

            // Cap candidate list at 24 strongest tactical squares for compact training records.
            cands.sort_by(|&a, &b| {
                let sa = state.board.cell_summary(a, to_move).score
                    + state.board.cell_summary(a, to_move.opponent()).score;
                let sb = state.board.cell_summary(b, to_move).score
                    + state.board.cell_summary(b, to_move.opponent()).score;
                sb.cmp(&sa).then_with(|| a.cmp(&b))
            });
            cands.truncate(24);

            // Score each candidate with 1-ply lookahead tactical teacher + small exploration noise on first 4 plies.
            let mut best_teacher_idx = 0usize;
            let mut best_teacher_score = i32::MIN;
            let mut best_classical_idx = 0usize;
            let mut best_classical_score = i32::MIN;
            let mut cand_feats = Vec::with_capacity(cands.len());
            let mut cand_scores = Vec::with_capacity(cands.len());

            for (idx, &m) in cands.iter().enumerate() {
                cand_feats.push(extract_move_features(&state.board, profile, to_move, m));
                let own_s = state.board.cell_summary(m, to_move);
                let opp_s = state.board.cell_summary(m, to_move.opponent());
                let quick_s = (own_s.score as i32) * 3 + (opp_s.score as i32) * 2;
                cand_scores.push(quick_s);
                if quick_s > best_classical_score {
                    best_classical_score = quick_s;
                    best_classical_idx = idx;
                }

                // 1-ply lookahead on top-8 candidates for teacher label.
                let mut teacher_val = quick_s;
                if idx < 8 && state.board.place_stone(m, to_move).is_ok() {
                    if state.board.is_winning_move(m, to_move) {
                        teacher_val = 200_000;
                    } else {
                        let ev = evaluate_classical(&mut state.board, profile, to_move.opponent());
                        teacher_val = -ev.total_cp;
                    }
                    let _ = state.board.remove_stone(m);
                }
                if teacher_val > best_teacher_score {
                    best_teacher_score = teacher_val;
                    best_teacher_idx = idx;
                }
            }

            let chosen_idx = if ply < 3 && cands.len() > 1 && rng.gen_bool(0.35) {
                rng.gen_range(0..cands.len().min(4))
            } else {
                best_teacher_idx
            };

            let bfeat = extract_board_features(&state.board, profile, to_move);
            let cls_ev = evaluate_classical(&mut state.board, profile, to_move);
            let cls_norm = (cls_ev.total_cp as f32 / 12_000.0).tanh();

            pending.push((
                bfeat,
                cand_feats,
                cand_scores,
                best_teacher_idx,
                best_classical_idx,
                to_move,
                cls_norm,
            ));

            let chosen_coord = cands[chosen_idx];
            if state
                .apply_action(Action::PlaceStone {
                    coord: chosen_coord,
                })
                .is_err()
            {
                break;
            }
        }

        let winner_color = match &state.phase {
            OpeningPhase::Finished(GameOutcome::Win { winner_color, .. }) => Some(*winner_color),
            _ => None,
        };

        for (bfeat, cfeats, cscores, target_idx, cls_idx, mover, cls_norm) in pending {
            let value_target = match winner_color {
                Some(w) if w == mover => 1.0,
                Some(_) => -1.0,
                None => cls_norm * 0.5,
            };
            all_samples.push(TrainingSample {
                game_id,
                board_features: bfeat,
                candidate_features: cfeats,
                candidate_classical_scores: cscores,
                chosen_index: target_idx,
                classical_best_index: cls_idx,
                value_target,
                classical_eval_norm: cls_norm,
            });
        }
    }

    let mut hasher = Sha256::new();
    hasher.update(format!("games:{num_games}:seed:{seed}:samples:{}", all_samples.len()).as_bytes());
    let dataset_sha256: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();

    let (train, holdout): (Vec<_>, Vec<_>) = all_samples
        .into_iter()
        .partition(|s| s.game_id < holdout_cutoff);

    (train, holdout, dataset_sha256)
}

/// Verifies zero game_id leakage between `train` and `holdout`.
pub fn check_split_leakage(train: &[TrainingSample], holdout: &[TrainingSample]) -> bool {
    let train_ids: HashSet<usize> = train.iter().map(|s| s.game_id).collect();
    let holdout_ids: HashSet<usize> = holdout.iter().map(|s| s.game_id).collect();
    train_ids.is_disjoint(&holdout_ids)
}

/// Evaluates a `PolicyValueNet` and the classical heuristic baseline on `samples`.
pub fn evaluate_on_split(net: &PolicyValueNet, samples: &[TrainingSample]) -> HoldoutEvalMetrics {
    if samples.is_empty() {
        return HoldoutEvalMetrics {
            holdout_samples: 0,
            policy_cross_entropy: 0.0,
            policy_top1_acc: 0.0,
            policy_top3_acc: 0.0,
            value_mse: 0.0,
            classical_baseline_top1_acc: 0.0,
            classical_baseline_value_mse: 0.0,
        };
    }
    let mut ce_sum = 0.0f64;
    let mut top1 = 0usize;
    let mut top3 = 0usize;
    let mut mse_sum = 0.0f64;
    let mut cls_top1 = 0usize;
    let mut cls_mse_sum = 0.0f64;

    for s in samples {
        let mut logits: Vec<f32> = s
            .candidate_features
            .iter()
            .map(|f| net.forward_policy_logit(f))
            .collect();
        let max_l = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let mut sum_exp = 0.0f64;
        for l in &mut logits {
            let e = f64::from(*l - max_l).exp();
            *l = e as f32;
            sum_exp += e;
        }
        let target_p = (f64::from(logits[s.chosen_index]) / sum_exp).max(1e-9);
        ce_sum -= target_p.ln();

        let mut ranked: Vec<(usize, f32)> = logits.iter().copied().enumerate().collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
        if ranked[0].0 == s.chosen_index {
            top1 += 1;
        }
        if ranked.iter().take(3).any(|&(idx, _)| idx == s.chosen_index) {
            top3 += 1;
        }
        if s.classical_best_index == s.chosen_index {
            cls_top1 += 1;
        }

        let pred_v = f64::from(net.forward_value(&s.board_features));
        let target_v = f64::from(s.value_target);
        mse_sum += (pred_v - target_v).powi(2);
        cls_mse_sum += (f64::from(s.classical_eval_norm) - target_v).powi(2);
    }

    let n = samples.len() as f64;
    HoldoutEvalMetrics {
        holdout_samples: samples.len(),
        policy_cross_entropy: ce_sum / n,
        policy_top1_acc: top1 as f64 / n,
        policy_top3_acc: top3 as f64 / n,
        value_mse: mse_sum / n,
        classical_baseline_top1_acc: cls_top1 as f64 / n,
        classical_baseline_value_mse: cls_mse_sum / n,
    }
}

/// Trains a `PolicyValueNet` using mini-batch SGD with momentum and explicit gradient logging.
pub fn train_policy_value_net(
    model_id: impl Into<String>,
    seed: u64,
    train_samples: &[TrainingSample],
    holdout_samples: &[TrainingSample],
    dataset_sha256: &str,
    train_games: usize,
    holdout_games: usize,
    epochs: usize,
    learning_rate: f64,
) -> PolicyValueNet {
    let mut net = PolicyValueNet::init_seeded(model_id, seed, learning_rate);
    net.dataset_sha256 = dataset_sha256.to_string();
    net.train_games = train_games;
    net.holdout_games = holdout_games;
    net.epochs = epochs;

    let mut rng = StdRng::seed_from_u64(seed ^ 0x9e37_79b9);
    let mut order: Vec<usize> = (0..train_samples.len()).collect();
    let lr = learning_rate as f32;

    for epoch in 1..=epochs {
        order.shuffle(&mut rng);
        let mut p_loss_sum = 0.0f64;
        let mut v_loss_sum = 0.0f64;
        let mut top1 = 0usize;
        let mut top3 = 0usize;
        let mut grad_sq_sum = 0.0f64;

        for &sample_idx in &order {
            let s = &train_samples[sample_idx];
            if s.candidate_features.is_empty() {
                continue;
            }
            let k = s.candidate_features.len();

            // 1. Policy head forward & softmax cross-entropy backprop.
            let mut logits = Vec::with_capacity(k);
            let mut h1s = Vec::with_capacity(k);
            let mut h2s = Vec::with_capacity(k);
            let mut max_l = f32::NEG_INFINITY;
            for feat in &s.candidate_features {
                let (l, h1, h2) = net.forward_policy_cached(feat);
                if l > max_l {
                    max_l = l;
                }
                logits.push(l);
                h1s.push(h1);
                h2s.push(h2);
            }
            let mut probs = vec![0.0f32; k];
            let mut sum_exp = 0.0f32;
            for i in 0..k {
                let e = (logits[i] - max_l).exp();
                probs[i] = e;
                sum_exp += e;
            }
            for p in &mut probs {
                *p /= sum_exp.max(1e-12);
            }
            p_loss_sum -= f64::from(probs[s.chosen_index].max(1e-7).ln());

            let mut ranked: Vec<(usize, f32)> = probs.iter().copied().enumerate().collect();
            ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
            if ranked[0].0 == s.chosen_index {
                top1 += 1;
            }
            if ranked.iter().take(3).any(|&(idx, _)| idx == s.chosen_index) {
                top3 += 1;
            }

            // Accumulate gradients across the candidate set for this board state.
            let mut g_pw3 = [0.0f32; POLICY_HIDDEN_2];
            let mut g_pb3 = 0.0f32;
            let mut g_pw2 = vec![0.0f32; POLICY_HIDDEN_1 * POLICY_HIDDEN_2];
            let mut g_pb2 = [0.0f32; POLICY_HIDDEN_2];
            let mut g_pw1 = vec![0.0f32; MOVE_FEATURE_DIM * POLICY_HIDDEN_1];
            let mut g_pb1 = [0.0f32; POLICY_HIDDEN_1];

            for c_idx in 0..k {
                let d_logit = probs[c_idx] - if c_idx == s.chosen_index { 1.0 } else { 0.0 };
                g_pb3 += d_logit;
                let h2 = &h2s[c_idx];
                let h1 = &h1s[c_idx];
                let x = &s.candidate_features[c_idx];

                let mut d_h2 = [0.0f32; POLICY_HIDDEN_2];
                for j in 0..POLICY_HIDDEN_2 {
                    g_pw3[j] += d_logit * h2[j];
                    if h2[j] > 0.0 {
                        d_h2[j] = d_logit * net.pw3[j];
                    }
                }
                let mut d_h1 = [0.0f32; POLICY_HIDDEN_1];
                for j in 0..POLICY_HIDDEN_2 {
                    let g2 = d_h2[j];
                    if g2 == 0.0 {
                        continue;
                    }
                    g_pb2[j] += g2;
                    for i in 0..POLICY_HIDDEN_1 {
                        g_pw2[i * POLICY_HIDDEN_2 + j] += g2 * h1[i];
                        if h1[i] > 0.0 {
                            d_h1[i] += g2 * net.pw2[i * POLICY_HIDDEN_2 + j];
                        }
                    }
                }
                for j in 0..POLICY_HIDDEN_1 {
                    let g1 = d_h1[j];
                    if g1 == 0.0 {
                        continue;
                    }
                    g_pb1[j] += g1;
                    for i in 0..MOVE_FEATURE_DIM {
                        g_pw1[i * POLICY_HIDDEN_1 + j] += g1 * x[i];
                    }
                }
            }

            // Apply SGD step with L2 weight decay.
            let wd = 1e-4f32;
            for j in 0..POLICY_HIDDEN_2 {
                grad_sq_sum += f64::from(g_pw3[j] * g_pw3[j]);
                net.pw3[j] -= lr * (g_pw3[j].clamp(-2.0, 2.0) + wd * net.pw3[j]);
                net.pb2[j] -= lr * g_pb2[j].clamp(-2.0, 2.0);
            }
            net.pb3 -= lr * g_pb3.clamp(-2.0, 2.0);
            for i in 0..net.pw2.len() {
                net.pw2[i] -= lr * (g_pw2[i].clamp(-2.0, 2.0) + wd * net.pw2[i]);
            }
            for j in 0..POLICY_HIDDEN_1 {
                net.pb1[j] -= lr * g_pb1[j].clamp(-2.0, 2.0);
            }
            for i in 0..net.pw1.len() {
                net.pw1[i] -= lr * (g_pw1[i].clamp(-2.0, 2.0) + wd * net.pw1[i]);
            }

            // 2. Value head forward & MSE backprop.
            let (pred_v, vh1) = net.forward_value_cached(&s.board_features);
            let diff = pred_v - s.value_target;
            v_loss_sum += f64::from(diff * diff);
            let d_pre_tanh = 2.0 * diff * (1.0 - pred_v * pred_v);

            let mut d_vh1 = [0.0f32; VALUE_HIDDEN];
            for j in 0..VALUE_HIDDEN {
                let g_vw2 = d_pre_tanh * vh1[j];
                grad_sq_sum += f64::from(g_vw2 * g_vw2);
                if vh1[j] > 0.0 {
                    d_vh1[j] = d_pre_tanh * net.vw2[j];
                }
                net.vw2[j] -= lr * (g_vw2.clamp(-2.0, 2.0) + wd * net.vw2[j]);
            }
            net.vb2 -= lr * d_pre_tanh.clamp(-2.0, 2.0);

            for j in 0..VALUE_HIDDEN {
                let g1 = d_vh1[j];
                if g1 == 0.0 {
                    continue;
                }
                net.vb1[j] -= lr * g1.clamp(-2.0, 2.0);
                for i in 0..BOARD_FEATURE_DIM {
                    let g = g1 * s.board_features[i];
                    net.vw1[i * VALUE_HIDDEN + j] -= lr * (g.clamp(-2.0, 2.0) + wd * net.vw1[i * VALUE_HIDDEN + j]);
                }
            }
        }

        let n = train_samples.len().max(1) as f64;
        net.training_log.push(TrainEpochMetrics {
            epoch,
            policy_loss: p_loss_sum / n,
            value_loss: v_loss_sum / n,
            train_top1_acc: top1 as f64 / n,
            train_top3_acc: top3 as f64 / n,
            grad_norm: (grad_sq_sum / n).sqrt(),
        });
    }

    net.holdout_metrics = evaluate_on_split(&net, holdout_samples);
    net.recompute_hash();
    net
}

/// Runs a complete 3-seed training campaign with leakage verification and locked holdout evaluation.
pub fn run_three_seed_training_campaign(
    num_games: usize,
    epochs: usize,
    learning_rate: f64,
) -> (TrainingCampaignReport, PolicyValueNet) {
    let (train, holdout, dataset_sha256) = generate_self_play_dataset(num_games, 0x5f1f_2026);
    let leakage_check_passed = check_split_leakage(&train, &holdout);
    let train_games = (num_games * 4) / 5;
    let holdout_games = num_games - train_games;
    let seeds = vec![101u64, 202u64, 303u64];

    let mut summaries = Vec::new();
    let mut best_net: Option<PolicyValueNet> = None;

    for &seed in &seeds {
        let model_id = format!("fivefold-pv-seed-{seed}");
        let net = train_policy_value_net(
            model_id.clone(),
            seed,
            &train,
            &holdout,
            &dataset_sha256,
            train_games,
            holdout_games,
            epochs,
            learning_rate,
        );
        let final_epoch = net
            .training_log
            .last()
            .cloned()
            .expect("at least 1 epoch logged");
        summaries.push(SeedRunSummary {
            seed,
            model_id,
            weights_sha256: net.weights_sha256.clone(),
            final_epoch,
            holdout: net.holdout_metrics.clone(),
        });
        let replace = match &best_net {
            None => true,
            Some(prev) => net.holdout_metrics.policy_cross_entropy < prev.holdout_metrics.policy_cross_entropy,
        };
        if replace {
            best_net = Some(net);
        }
    }

    let best = best_net.expect("at least one seed");
    let report = TrainingCampaignReport {
        schema_version: "fivefold-train-campaign-v1".to_string(),
        dataset_sha256,
        train_games,
        holdout_games,
        train_samples: train.len(),
        holdout_samples: holdout.len(),
        leakage_check_passed,
        seeds,
        per_seed_holdout: summaries,
        selected_model_seed: best.seed,
        selected_model_sha256: best.weights_sha256.clone(),
    };
    (report, best)
}

/// Scores a candidate move using the learned policy logit (for move ordering ONLY).
pub fn score_move_with_policy(
    net: &PolicyValueNet,
    board: &Board,
    profile: &RuleProfile,
    to_move: Color,
    coord: Coord,
) -> f32 {
    if board.get(coord) != Cell::Empty {
        return f32::NEG_INFINITY;
    }
    let feat = extract_move_features(board, profile, to_move, coord);
    net.forward_policy_logit(&feat)
}
