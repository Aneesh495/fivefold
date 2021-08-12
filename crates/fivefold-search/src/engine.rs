use rand::{rngs::StdRng, Rng, SeedableRng};
use serde::{Deserialize, Serialize};

use fivefold_core::{Action, Cell, Color, Coord, GameState, OpeningPhase, SwapDecision, ZOBRIST};
use fivefold_eval::evaluate_classical;
use fivefold_threat::{
    solve_vcf, solve_vct, ProofCertificate, ProofStatus, VcfLimits, VctLimits,
};

use crate::alphabeta::{search_alpha_beta, EvalMode, RootCandidateAdvice, SearchLimits};

/// Explicitly separates certified tactical proofs from heuristic engine recommendations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdviceCertainty {
    CertifiedProof,
    HeuristicBoundedSearch,
    OpeningProtocolDecision,
}

/// Complete engine recommendation for any `GameState` (opening or normal play).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineAdvice {
    pub profile_slug: String,
    pub profile_version: String,
    pub root_zobrist_hex: String,
    pub phase: OpeningPhase,
    pub recommended_action: Action,
    pub certainty: AdviceCertainty,
    pub score_cp: i32,
    pub completed_depth: usize,
    pub nodes_explored: u64,
    pub elapsed_ms: u64,
    pub timed_out: bool,
    pub summary: String,
    pub proof_certificate: Option<ProofCertificate>,
    pub top_candidates: Vec<RootCandidateAdviceWrapper>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RootCandidateAdviceWrapper {
    pub coord: Coord,
    pub algebraic: String,
    pub score_cp: i32,
}

/// Search configuration for `choose_engine_action`.
#[derive(Debug, Clone, Copy)]
pub struct EngineConfig {
    pub search_limits: SearchLimits,
    pub vcf_limits: VcfLimits,
    pub vct_limits: Option<VctLimits>,
    pub seed: u64,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            search_limits: SearchLimits::default(),
            vcf_limits: VcfLimits {
                max_depth: 10,
                max_nodes: 25_000,
                time_limit_ms: 250,
            },
            vct_limits: None,
            seed: 42,
        }
    }
}

/// Computes the engine's recommended `Action` for `state` under `eval_mode` and `config`.
///
/// Guarantees a legal action whenever `state` is non-terminal, and explicitly labels whether the
/// recommendation is a certified VCF/VCT proof or an unresolved heuristic search.
pub fn choose_engine_action(
    state: &mut GameState,
    eval_mode: EvalMode<'_>,
    config: EngineConfig,
) -> Option<EngineAdvice> {
    if state.phase.is_terminal() {
        return None;
    }

    let n = state.profile.board_size;
    let mid = n / 2;
    let root_zobrist_hex = ZOBRIST.hash_state(state).to_hex();
    let mut rng = StdRng::seed_from_u64(config.seed ^ (state.history.len() as u64));

    match &state.phase {
        OpeningPhase::Swap2Place1 => {
            let coord = Coord::new(mid, mid);
            return Some(opening_advice(state, root_zobrist_hex, Action::PlaceStone { coord }, 0, "Swap2 Move 1: anchor near center"));
        }
        OpeningPhase::Swap2Place2 => {
            let offsets = [(-1i16, 0i16), (0, 1), (1, 1), (-1, 1)];
            let (dr, dc) = offsets[rng.gen_range(0..offsets.len())];
            let coord = pick_empty_near(state, Coord::new(mid, mid), dr, dc);
            return Some(opening_advice(state, root_zobrist_hex, Action::PlaceStone { coord }, 0, "Swap2 Move 2: balanced adjacent stone"));
        }
        OpeningPhase::Swap2Place3 => {
            let offsets = [(1i16, -1i16), (-1, 1), (0, 2), (2, 1)];
            let (dr, dc) = offsets[rng.gen_range(0..offsets.len())];
            let coord = pick_empty_near(state, Coord::new(mid, mid), dr, dc);
            return Some(opening_advice(state, root_zobrist_hex, Action::PlaceStone { coord }, 0, "Swap2 Move 3: balanced third opening stone"));
        }
        OpeningPhase::Swap2FirstChoice => {
            // Evaluate board from White's perspective; if position strongly favors Black or White,
            // take that side; if near balanced, either take White or PlaceTwoMore.
            let ev = evaluate_classical(&mut state.board, &state.profile, Color::White).total_cp;
            let decision = if ev < -220 {
                SwapDecision::TakeBlack
            } else if ev > 220 {
                SwapDecision::TakeWhite
            } else if rng.gen_bool(0.4) {
                SwapDecision::PlaceTwoMore
            } else {
                SwapDecision::TakeWhite
            };
            return Some(opening_advice(
                state,
                root_zobrist_hex,
                Action::SwapChoice { decision },
                ev,
                &format!("Swap2 first decision ({decision:?}) based on static balance {ev} cp"),
            ));
        }
        OpeningPhase::Swap2Place4 | OpeningPhase::Swap2Place5 => {
            let legal = state.legal_stone_coords();
            let center = Coord::new(mid, mid);
            let mut best = legal[0];
            let mut best_d = u8::MAX;
            for c in legal {
                let d = c.chebyshev_dist(center);
                if d < best_d && d >= 1 {
                    best_d = d;
                    best = c;
                }
            }
            return Some(opening_advice(state, root_zobrist_hex, Action::PlaceStone { coord: best }, 0, "Swap2 extra stone placement"));
        }
        OpeningPhase::Swap2SecondChoice => {
            let ev_black = evaluate_classical(&mut state.board, &state.profile, Color::Black).total_cp;
            let decision = if ev_black >= 0 {
                SwapDecision::TakeBlack
            } else {
                SwapDecision::TakeWhite
            };
            return Some(opening_advice(
                state,
                root_zobrist_hex,
                Action::SwapChoice { decision },
                ev_black,
                &format!("Swap2 second decision ({decision:?}) with Black score {ev_black} cp"),
            ));
        }
        OpeningPhase::SoosyrvMove1Center => {
            let coord = Coord::new(mid, mid);
            return Some(opening_advice(state, root_zobrist_hex, Action::PlaceStone { coord }, 0, "Soosyrv-8 Move 1 at board center"));
        }
        OpeningPhase::SoosyrvMove2 | OpeningPhase::SoosyrvMove3 => {
            let legal = state.legal_stone_coords();
            let coord = legal[rng.gen_range(0..legal.len())];
            return Some(opening_advice(state, root_zobrist_hex, Action::PlaceStone { coord }, 0, "Soosyrv-8 opening box placement"));
        }
        OpeningPhase::SoosyrvSwap1 | OpeningPhase::SoosyrvSwap2 => {
            let ev_black = evaluate_classical(&mut state.board, &state.profile, Color::Black).total_cp;
            let decision = if ev_black > 180 {
                SwapDecision::TakeBlack
            } else {
                SwapDecision::TakeWhite
            };
            return Some(opening_advice(
                state,
                root_zobrist_hex,
                Action::SwapChoice { decision },
                ev_black,
                &format!("Soosyrv-8 swap decision ({decision:?})"),
            ));
        }
        OpeningPhase::SoosyrvMove4 => {
            let res = search_alpha_beta(&mut state.board, &state.profile, Color::White, eval_mode, config.search_limits);
            let coord = res.best_move.unwrap_or_else(|| state.legal_stone_coords()[0]);
            return Some(opening_advice(state, root_zobrist_hex, Action::PlaceStone { coord }, res.score_cp, "Soosyrv-8 Move 4"));
        }
        OpeningPhase::SoosyrvPropose5 => {
            let check_renju = state.profile.has_forbidden_moves(Color::Black);
            let mut ranked = fivefold_core::renju::legal_squares_for_color(
                &mut state.board,
                Color::Black,
                check_renju,
            );
            let center = Coord::new(mid, mid);
            ranked.sort_by_key(|c| c.chebyshev_dist(center));
            ranked.truncate(3.min(ranked.len()));
            return Some(opening_advice(
                state,
                root_zobrist_hex,
                Action::ProposeFifthMoves { candidates: ranked },
                0,
                "Soosyrv-8 proposing balanced 5th-move candidates",
            ));
        }
        OpeningPhase::SoosyrvChoose5 => {
            let cands = state.proposed_fifth_moves.clone();
            let coord = cands[0];
            return Some(opening_advice(
                state,
                root_zobrist_hex,
                Action::SelectFifthMove { coord },
                0,
                "Soosyrv-8 selecting fifth move",
            ));
        }
        OpeningPhase::NormalPlay => {}
        OpeningPhase::Finished(_) => return None,
    }

    // NormalPlay: try fast VCF proof first (if time budget allows), then optionally VCT,
    // else fall back to PVS alpha-beta search.
    let to_move = state.to_move_color?;

    if config.vcf_limits.max_nodes > 0 && config.vcf_limits.time_limit_ms > 0 {
        let vcf_cert = solve_vcf(
            "advice-vcf",
            &mut state.board,
            &state.profile,
            "normal",
            to_move,
            config.vcf_limits,
        );
        if let ProofStatus::ProvedWin {
            winner,
            depth_bound,
            winning_move: Some(m),
        } = vcf_cert.status
        {
            let alg = m.to_algebraic(n);
            let nodes_explored = vcf_cert.nodes_explored;
            let elapsed_ms = vcf_cert.elapsed_ms;
            return Some(EngineAdvice {
                profile_slug: state.profile.slug.clone(),
                profile_version: state.profile.version.clone(),
                root_zobrist_hex,
                phase: state.phase.clone(),
                recommended_action: Action::PlaceStone { coord: m },
                certainty: AdviceCertainty::CertifiedProof,
                score_cp: 99_000,
                completed_depth: depth_bound,
                nodes_explored,
                elapsed_ms,
                timed_out: false,
                summary: format!(
                    "Certified VCF win for {} playing {} within depth {}",
                    winner.label(),
                    alg,
                    depth_bound
                ),
                proof_certificate: Some(vcf_cert),
                top_candidates: vec![RootCandidateAdviceWrapper {
                    coord: m,
                    algebraic: alg,
                    score_cp: 99_000,
                }],
            });
        }
    }

    if let Some(vct_limits) = config.vct_limits {
        let vct_cert = solve_vct(
            "advice-vct",
            &mut state.board,
            &state.profile,
            "normal",
            to_move,
            vct_limits,
        );
        if let ProofStatus::ProvedWin {
            winner,
            depth_bound,
            winning_move: Some(m),
        } = vct_cert.status
        {
            let alg = m.to_algebraic(n);
            let nodes_explored = vct_cert.nodes_explored;
            let elapsed_ms = vct_cert.elapsed_ms;
            return Some(EngineAdvice {
                profile_slug: state.profile.slug.clone(),
                profile_version: state.profile.version.clone(),
                root_zobrist_hex,
                phase: state.phase.clone(),
                recommended_action: Action::PlaceStone { coord: m },
                certainty: AdviceCertainty::CertifiedProof,
                score_cp: 95_000,
                completed_depth: depth_bound,
                nodes_explored,
                elapsed_ms,
                timed_out: false,
                summary: format!(
                    "Certified VCT win for {} playing {} within depth {}",
                    winner.label(),
                    alg,
                    depth_bound
                ),
                proof_certificate: Some(vct_cert),
                top_candidates: vec![RootCandidateAdviceWrapper {
                    coord: m,
                    algebraic: alg,
                    score_cp: 95_000,
                }],
            });
        }
    }

    let ab = search_alpha_beta(
        &mut state.board,
        &state.profile,
        to_move,
        eval_mode,
        config.search_limits,
    );
    let chosen = ab.best_move.or_else(|| state.legal_stone_coords().into_iter().next())?;
    let alg = chosen.to_algebraic(n);
    let top_candidates = ab
        .top_candidates
        .into_iter()
        .map(|RootCandidateAdvice { coord, score_cp }| RootCandidateAdviceWrapper {
            coord,
            algebraic: coord.to_algebraic(n),
            score_cp,
        })
        .collect();

    Some(EngineAdvice {
        profile_slug: state.profile.slug.clone(),
        profile_version: state.profile.version.clone(),
        root_zobrist_hex,
        phase: state.phase.clone(),
        recommended_action: Action::PlaceStone { coord: chosen },
        certainty: AdviceCertainty::HeuristicBoundedSearch,
        score_cp: ab.score_cp,
        completed_depth: ab.completed_depth,
        nodes_explored: ab.nodes_explored,
        elapsed_ms: ab.elapsed_ms,
        timed_out: ab.timed_out,
        summary: if ab.is_exact_mate {
            format!(
                "Bounded search mate line for {} at {} (depth {}, score {} cp)",
                to_move.label(),
                alg,
                ab.completed_depth,
                ab.score_cp
            )
        } else {
            format!(
                "Unresolved bounded search (depth {}, {} nodes): best heuristic move {}",
                ab.completed_depth, ab.nodes_explored, alg
            )
        },
        proof_certificate: None,
        top_candidates,
    })
}

fn pick_empty_near(state: &GameState, anchor: Coord, dr: i16, dc: i16) -> Coord {
    let n = state.profile.board_size;
    if let Some(c) = anchor.step(dr, dc, 1, n) {
        if state.board.get(c) == Cell::Empty {
            return c;
        }
    }
    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if state.board.get(coord) == Cell::Empty {
                return coord;
            }
        }
    }
    anchor
}

fn opening_advice(
    state: &GameState,
    root_zobrist_hex: String,
    action: Action,
    score_cp: i32,
    msg: &str,
) -> EngineAdvice {
    EngineAdvice {
        profile_slug: state.profile.slug.clone(),
        profile_version: state.profile.version.clone(),
        root_zobrist_hex,
        phase: state.phase.clone(),
        recommended_action: action,
        certainty: AdviceCertainty::OpeningProtocolDecision,
        score_cp,
        completed_depth: 1,
        nodes_explored: 1,
        elapsed_ms: 0,
        timed_out: false,
        summary: msg.to_string(),
        proof_certificate: None,
        top_candidates: Vec::new(),
    }
}
