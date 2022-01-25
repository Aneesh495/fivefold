use serde::{Deserialize, Serialize};

use fivefold_core::{
    format_algebraic_history, Action, Color, GameOutcome, GameState, OpeningPhase, RuleProfile,
    RuleProfileId, Seat,
};
use fivefold_eval::PolicyValueNet;
use fivefold_search::{
    choose_engine_action, run_puct_guide, EngineConfig, EvalMode, PuctConfig, SearchLimits,
};
use fivefold_threat::VcfLimits;

use crate::opening_suite::{build_frozen_opening_suite, FrozenOpeningLine};

/// Engine family competing inside cross-engine arbiter matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArbiterEngineKind {
    ClassicalAlphaBeta,
    LearnedAlphaBeta,
    PuctPolicyGuide,
}

impl ArbiterEngineKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::ClassicalAlphaBeta => "Classical AlphaBeta",
            Self::LearnedAlphaBeta => "Learned AlphaBeta",
            Self::PuctPolicyGuide => "PUCT Policy Guide",
        }
    }
}

/// Result of a single side-swapped game pair `(Seat1=A vs Seat2=B, then Seat1=B vs Seat2=A)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArbiterGameRecord {
    pub opening_id: String,
    pub profile_slug: String,
    pub engine_seat1: ArbiterEngineKind,
    pub engine_seat2: ArbiterEngineKind,
    pub winner_seat: Option<Seat>,
    pub winner_color: Option<Color>,
    pub plies: usize,
    pub algebraic_tail: String,
}

/// Head-to-head arbiter comparison report across opening lines and profiles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArbiterMatchSummary {
    pub engine_a: ArbiterEngineKind,
    pub engine_b: ArbiterEngineKind,
    pub total_games: usize,
    pub engine_a_wins: usize,
    pub engine_b_wins: usize,
    pub draws: usize,
    pub engine_a_score_rate: f64,
    pub records: Vec<ArbiterGameRecord>,
}

/// Runs side-swapped paired matches between `engine_a` and `engine_b` across up to
/// `max_opening_pairs` frozen openings from `build_frozen_opening_suite`.
pub fn run_cross_engine_arbiter(
    engine_a: ArbiterEngineKind,
    engine_b: ArbiterEngineKind,
    net: &PolicyValueNet,
    max_opening_pairs: usize,
    max_plies: usize,
) -> ArbiterMatchSummary {
    let suite = build_frozen_opening_suite(2026);
    let selected: Vec<FrozenOpeningLine> = suite
        .lines
        .into_iter()
        .filter(|l| {
            matches!(
                l.profile_id,
                RuleProfileId::Freestyle15 | RuleProfileId::StandardSwap2 | RuleProfileId::RenjuRifDirect
            )
        })
        .take(max_opening_pairs.max(1))
        .collect();

    let mut records = Vec::with_capacity(selected.len() * 2);
    let mut a_wins = 0usize;
    let mut b_wins = 0usize;
    let mut draws = 0usize;

    for line in &selected {
        for swap_seats in [false, true] {
            let (s1, s2) = if !swap_seats {
                (engine_a, engine_b)
            } else {
                (engine_b, engine_a)
            };
            let rec = play_arbiter_single_game(line, s1, s2, net, max_plies);
            match rec.winner_seat {
                Some(Seat::PlayerOne) => {
                    if !swap_seats {
                        a_wins += 1;
                    } else {
                        b_wins += 1;
                    }
                }
                Some(Seat::PlayerTwo) => {
                    if !swap_seats {
                        b_wins += 1;
                    } else {
                        a_wins += 1;
                    }
                }
                None => draws += 1,
            }
            records.push(rec);
        }
    }

    let total_games = records.len();
    let score_rate = if total_games > 0 {
        (a_wins as f64 + 0.5 * (draws as f64)) / (total_games as f64)
    } else {
        0.5
    };

    ArbiterMatchSummary {
        engine_a,
        engine_b,
        total_games,
        engine_a_wins: a_wins,
        engine_b_wins: b_wins,
        draws,
        engine_a_score_rate: score_rate,
        records,
    }
}

fn play_arbiter_single_game(
    opening: &FrozenOpeningLine,
    seat1: ArbiterEngineKind,
    seat2: ArbiterEngineKind,
    net: &PolicyValueNet,
    max_plies: usize,
) -> ArbiterGameRecord {
    let profile = RuleProfile::from_id(opening.profile_id);
    let mut gs = GameState::new(profile).unwrap();
    for act in &opening.actions {
        if gs.apply_action(act.clone()).is_err() {
            break;
        }
    }

    for _ply in 0..max_plies {
        if matches!(gs.phase, OpeningPhase::Finished(_)) {
            break;
        }
        let active_engine = if gs.active_seat == Seat::PlayerOne { seat1 } else { seat2 };

        let chosen_action = match active_engine {
            ArbiterEngineKind::ClassicalAlphaBeta => {
                let Some(adv) = choose_engine_action(
                    &mut gs,
                    EvalMode::ClassicalOnly,
                    EngineConfig {
                        search_limits: SearchLimits {
                            max_depth: 2,
                            max_nodes: 320,
                            time_limit_ms: 30,
                            candidate_cap: 12,
                        },
                        vcf_limits: VcfLimits {
                            max_depth: 5,
                            max_nodes: 400,
                            time_limit_ms: 15,
                        },
                        ..Default::default()
                    },
                ) else {
                    break;
                };
                adv.recommended_action
            }
            ArbiterEngineKind::LearnedAlphaBeta => {
                let Some(adv) = choose_engine_action(
                    &mut gs,
                    EvalMode::LearnedBlended {
                        net,
                        value_weight: 0.25,
                    },
                    EngineConfig {
                        search_limits: SearchLimits {
                            max_depth: 2,
                            max_nodes: 320,
                            time_limit_ms: 30,
                            candidate_cap: 12,
                        },
                        vcf_limits: VcfLimits {
                            max_depth: 5,
                            max_nodes: 400,
                            time_limit_ms: 15,
                        },
                        ..Default::default()
                    },
                ) else {
                    break;
                };
                adv.recommended_action
            }
            ArbiterEngineKind::PuctPolicyGuide => {
                if let (OpeningPhase::NormalPlay, Some(to_move)) = (&gs.phase, gs.to_move_color) {
                    let rep = run_puct_guide(
                        &mut gs.board,
                        &gs.profile,
                        to_move,
                        Some(net),
                        PuctConfig {
                            simulations: 24,
                            c_puct: 1.4,
                            max_depth: 4,
                            max_children_per_node: 10,
                        },
                    );
                    if let Some(mv) = rep.best_move {
                        Action::PlaceStone { coord: mv }
                    } else if let Some(adv) = choose_engine_action(
                        &mut gs,
                        EvalMode::ClassicalOnly,
                        EngineConfig::default(),
                    ) {
                        adv.recommended_action
                    } else {
                        break;
                    }
                } else if let Some(adv) = choose_engine_action(
                    &mut gs,
                    EvalMode::LearnedPolicyRanking(net),
                    EngineConfig::default(),
                ) {
                    adv.recommended_action
                } else {
                    break;
                }
            }
        };

        if gs.apply_action(chosen_action).is_err() {
            break;
        }
    }

    let (winner_seat, winner_color) = match &gs.phase {
        OpeningPhase::Finished(GameOutcome::Win {
            winner_seat,
            winner_color,
            ..
        }) => (Some(*winner_seat), Some(*winner_color)),
        _ => (None, None),
    };

    let hist = format_algebraic_history(&gs);
    let tail = if hist.len() > 48 {
        hist[hist.len() - 48..].to_string()
    } else {
        hist
    };

    ArbiterGameRecord {
        opening_id: opening.opening_id.clone(),
        profile_slug: gs.profile.slug,
        engine_seat1: seat1,
        engine_seat2: seat2,
        winner_seat,
        winner_color,
        plies: gs.history.len(),
        algebraic_tail: tail,
    }
}
