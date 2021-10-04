use serde::{Deserialize, Serialize};

use fivefold_core::{
    canonicalize_state, renju::legal_squares_for_color, Color, Coord, GameState, OpeningPhase,
    SwapDecision,
};

use crate::alphabeta::{search_alpha_beta, EvalMode, SearchLimits};

/// Quantitative balance evaluation for Swap2 / Soosyrv choice phases.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwapEvaluationReport {
    pub phase: OpeningPhase,
    pub white_score_cp: i32,
    pub black_score_cp: i32,
    pub recommended_decision: SwapDecision,
    pub rationale: String,
    pub best_extra_pair: Option<(Coord, Coord)>,
}

/// Ranked candidate for Soosyrv-8 5th-move proposal, deduplicated modulo D4 symmetries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankedFifthProposal {
    pub coord: Coord,
    pub algebraic: String,
    pub score_for_black_cp: i32,
    pub canonical_key_prefix: String,
}

/// Evaluates Swap2/Soosyrv color-choice and 2-stone-extension options using bounded alpha-beta.
pub fn evaluate_swap_decision(
    state: &mut GameState,
    eval_mode: EvalMode<'_>,
    search_limits: SearchLimits,
) -> SwapEvaluationReport {
    let mut b_white = state.board.clone();
    let res_white = search_alpha_beta(
        &mut b_white,
        &state.profile,
        Color::White,
        eval_mode.clone(),
        search_limits,
    );
    let white_score_cp = res_white.score_cp;
    let black_score_cp = -white_score_cp;

    let allow_place_two = matches!(state.phase, OpeningPhase::Swap2FirstChoice);
    let mut best_extra_pair = None;

    let (recommended_decision, rationale) = if white_score_cp >= 180 {
        (
            SwapDecision::TakeWhite,
            format!("White holds +{white_score_cp} cp tactical initiative at move 4."),
        )
    } else if black_score_cp >= 180 {
        (
            SwapDecision::TakeBlack,
            format!("Black holds +{black_score_cp} cp structural advantage."),
        )
    } else if allow_place_two {
        // Find a balanced (White #4, Black #5) extension pair near center.
        let n = state.profile.board_size;
        let center = Coord::new(n / 2, n / 2);
        let mut near: Vec<Coord> = state
            .board
            .compute_move_masks()
            .neighborhood_r2
            .into_iter()
            .filter(|c| c.chebyshev_dist(center) <= 3)
            .collect();
        near.sort_by_key(|c| c.chebyshev_dist(center));
        if near.len() >= 2 {
            best_extra_pair = Some((near[0], near[1]));
        }
        (
            SwapDecision::PlaceTwoMore,
            format!(
                "Opening is within +/-180 cp balance (White {white_score_cp} cp); placing 2 extra stones shifts choice back to Seat 1."
            ),
        )
    } else if white_score_cp >= 0 {
        (
            SwapDecision::TakeWhite,
            format!("Balanced position ({white_score_cp} cp for White); taking White."),
        )
    } else {
        (
            SwapDecision::TakeBlack,
            format!("Balanced position ({black_score_cp} cp for Black); taking Black."),
        )
    };

    SwapEvaluationReport {
        phase: state.phase.clone(),
        white_score_cp,
        black_score_cp,
        recommended_decision,
        rationale,
        best_extra_pair,
    }
}

/// Ranks up to `max_proposals` (<= 8) symmetrically distinct Soosyrv-8 5th-move candidates for Black.
pub fn rank_soosyrv_fifth_proposals(
    state: &mut GameState,
    eval_mode: EvalMode<'_>,
    max_proposals: usize,
) -> Vec<RankedFifthProposal> {
    let n = state.profile.board_size;
    let center = state.center_coord();
    let check_renju = state.profile.has_forbidden_moves(Color::Black);
    let mut legal = legal_squares_for_color(&mut state.board, Color::Black, check_renju);
    legal.sort_by_key(|c| c.chebyshev_dist(center));
    legal.truncate(16);

    let mut seen_canon: Vec<Vec<u8>> = Vec::new();
    let mut proposals = Vec::new();

    for c in legal {
        let mut trial = state.clone();
        if trial.board.place_stone(c, Color::Black).is_err() {
            continue;
        }
        let canon = canonicalize_state(&trial);
        if seen_canon.contains(&canon.canonical_key) {
            continue;
        }
        seen_canon.push(canon.canonical_key.clone());

        // Evaluate resulting position from White's turn; negate for Black's minimax value.
        let res = search_alpha_beta(
            &mut trial.board,
            &trial.profile,
            Color::White,
            eval_mode.clone(),
            SearchLimits {
                max_depth: 2,
                max_nodes: 1_200,
                time_limit_ms: 40,
                candidate_cap: 12,
            },
        );
        let hex_prefix: String = canon
            .canonical_key
            .iter()
            .take(6)
            .map(|b| format!("{b:02x}"))
            .collect();
        proposals.push(RankedFifthProposal {
            coord: c,
            algebraic: c.to_algebraic(n),
            score_for_black_cp: -res.score_cp,
            canonical_key_prefix: hex_prefix,
        });
    }

    // In Soosyrv-8, White picks the WORST of the offered 5ths for Black, so Black wants
    // proposals clustered near balanced equality (highest worst-case / balanced score).
    proposals.sort_by(|a, b| b.score_for_black_cp.cmp(&a.score_for_black_cp));
    proposals.truncate(max_proposals.clamp(1, 8));
    proposals
}
