use serde::{Deserialize, Serialize};

use fivefold_core::{Action, GameOutcome, GameState, OpeningPhase, RuleProfile, RuleProfileId, Seat};
use fivefold_eval::PolicyValueNet;
use fivefold_search::{
    choose_engine_action, run_puct_guide, EngineConfig, EvalMode, PuctConfig, SearchLimits,
};
use fivefold_threat::VcfLimits;

use crate::opening_suite::build_frozen_opening_suite;

/// Participant profile competing in a multi-round Swiss tournament.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwissCompetitor {
    pub competitor_id: String,
    pub display_name: String,
    pub use_learned: bool,
    pub use_puct: bool,
    pub depth: usize,
    pub max_nodes: u64,
}

/// Standings row including Buchholz and Sonneborn-Berger tournament tie-breakers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SwissStandingRow {
    pub rank: usize,
    pub competitor_id: String,
    pub display_name: String,
    pub points_x2: usize,
    pub wins: usize,
    pub draws: usize,
    pub losses: usize,
    pub buchholz_x2: usize,
    pub sonneborn_berger_x4: usize,
}

/// Complete tournament summary and standings emitted by `run_swiss_tournament`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SwissTournamentReport {
    pub profile_slug: String,
    pub rounds: usize,
    pub games_played: usize,
    pub standings: Vec<SwissStandingRow>,
}

/// Runs a multi-round Swiss paired tournament across `competitors` using frozen openings.
pub fn run_swiss_tournament(
    profile_id: RuleProfileId,
    competitors: &[SwissCompetitor],
    net: &PolicyValueNet,
    rounds: usize,
    max_plies: usize,
) -> SwissTournamentReport {
    let profile = RuleProfile::from_id(profile_id);
    let suite = build_frozen_opening_suite(2026);
    let openings: Vec<_> = suite
        .lines
        .iter()
        .filter(|l| l.profile_id == profile_id)
        .collect();

    let n = competitors.len();
    let mut points_x2 = vec![0usize; n];
    let mut wins = vec![0usize; n];
    let mut draws = vec![0usize; n];
    let mut losses = vec![0usize; n];
    let mut opponents: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n]; // (opp_idx, my_pts_x2)
    let mut games_played = 0usize;

    for r in 0..rounds {
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&a, &b| points_x2[b].cmp(&points_x2[a]).then_with(|| a.cmp(&b)));

        let opening_opt = if openings.is_empty() {
            None
        } else {
            Some(openings[r % openings.len()])
        };

        for pair in order.chunks_exact(2) {
            let i = pair[0];
            let j = pair[1];
            let (s1, s2) = if r % 2 == 0 { (i, j) } else { (j, i) };
            let winner_seat = play_swiss_pair(
                &profile,
                opening_opt.map(|o| o.actions.as_slice()).unwrap_or(&[]),
                &competitors[s1],
                &competitors[s2],
                net,
                max_plies,
            );
            games_played += 1;

            match winner_seat {
                Some(Seat::PlayerOne) => {
                    points_x2[s1] += 2;
                    wins[s1] += 1;
                    losses[s2] += 1;
                    opponents[s1].push((s2, 2));
                    opponents[s2].push((s1, 0));
                }
                Some(Seat::PlayerTwo) => {
                    points_x2[s2] += 2;
                    wins[s2] += 1;
                    losses[s1] += 1;
                    opponents[s2].push((s1, 2));
                    opponents[s1].push((s2, 0));
                }
                None => {
                    points_x2[s1] += 1;
                    points_x2[s2] += 1;
                    draws[s1] += 1;
                    draws[s2] += 1;
                    opponents[s1].push((s2, 1));
                    opponents[s2].push((s1, 1));
                }
            }
        }
    }

    let mut standings: Vec<SwissStandingRow> = (0..n)
        .map(|i| {
            let buchholz_x2: usize = opponents[i].iter().map(|&(opp, _)| points_x2[opp]).sum();
            let sb_x4: usize = opponents[i]
                .iter()
                .map(|&(opp, my_pts)| my_pts * points_x2[opp])
                .sum();
            SwissStandingRow {
                rank: 0,
                competitor_id: competitors[i].competitor_id.clone(),
                display_name: competitors[i].display_name.clone(),
                points_x2: points_x2[i],
                wins: wins[i],
                draws: draws[i],
                losses: losses[i],
                buchholz_x2,
                sonneborn_berger_x4: sb_x4,
            }
        })
        .collect();

    standings.sort_by(|a, b| {
        b.points_x2
            .cmp(&a.points_x2)
            .then_with(|| b.sonneborn_berger_x4.cmp(&a.sonneborn_berger_x4))
            .then_with(|| b.buchholz_x2.cmp(&a.buchholz_x2))
            .then_with(|| a.competitor_id.cmp(&b.competitor_id))
    });
    for (idx, row) in standings.iter_mut().enumerate() {
        row.rank = idx + 1;
    }

    SwissTournamentReport {
        profile_slug: profile.slug,
        rounds,
        games_played,
        standings,
    }
}

fn play_swiss_pair(
    profile: &RuleProfile,
    opening_actions: &[Action],
    seat1: &SwissCompetitor,
    seat2: &SwissCompetitor,
    net: &PolicyValueNet,
    max_plies: usize,
) -> Option<Seat> {
    let mut gs = GameState::new(profile.clone()).unwrap();
    for act in opening_actions {
        if gs.apply_action(act.clone()).is_err() {
            break;
        }
    }

    for _ in 0..max_plies {
        if matches!(gs.phase, OpeningPhase::Finished(_)) {
            break;
        }
        let comp = if gs.active_seat == Seat::PlayerOne {
            seat1
        } else {
            seat2
        };

        let chosen = if comp.use_puct {
            if let (OpeningPhase::NormalPlay, Some(c)) = (&gs.phase, gs.to_move_color) {
                let p = run_puct_guide(
                    &mut gs.board,
                    &gs.profile,
                    c,
                    Some(net),
                    PuctConfig {
                        simulations: 16,
                        c_puct: 1.4,
                        max_depth: 4,
                        max_children_per_node: 8,
                    },
                );
                if let Some(mv) = p.best_move {
                    Action::PlaceStone { coord: mv }
                } else {
                    break;
                }
            } else {
                let Some(adv) = choose_engine_action(&mut gs, EvalMode::ClassicalOnly, EngineConfig::default()) else {
                    break;
                };
                adv.recommended_action
            }
        } else {
            let mode = if comp.use_learned {
                EvalMode::LearnedBlended {
                    net,
                    value_weight: 0.25,
                }
            } else {
                EvalMode::ClassicalOnly
            };
            let Some(adv) = choose_engine_action(
                &mut gs,
                mode,
                EngineConfig {
                    search_limits: SearchLimits {
                        max_depth: comp.depth,
                        max_nodes: comp.max_nodes,
                        time_limit_ms: 25,
                        candidate_cap: 12,
                    },
                    vcf_limits: VcfLimits {
                        max_depth: 5,
                        max_nodes: 350,
                        time_limit_ms: 15,
                    },
                    ..Default::default()
                },
            ) else {
                break;
            };
            adv.recommended_action
        };

        if gs.apply_action(chosen).is_err() {
            break;
        }
    }

    match &gs.phase {
        OpeningPhase::Finished(GameOutcome::Win { winner_seat, .. }) => Some(*winner_seat),
        _ => None,
    }
}
