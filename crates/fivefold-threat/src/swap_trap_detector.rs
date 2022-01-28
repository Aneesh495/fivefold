use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Color, Coord, GameState, OpeningPhase, SwapDecision};

use crate::certificate::ProofStatus;
use crate::vcf::{solve_vcf, VcfLimits};
use crate::vct::{solve_vct, VctLimits};

/// Diagnostic report inspecting whether an opening position contains an immediate tactical trap
/// that makes Swap2/Soosyrv-8 swap mandatory or risky.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpeningTrapReport {
    pub profile_slug: String,
    pub phase_label: String,
    pub black_has_forced_vcf: bool,
    pub black_has_forced_vct: bool,
    pub white_has_forced_vcf: bool,
    pub key_trap_move: Option<Coord>,
    pub recommended_swap: SwapDecision,
    pub explanation: String,
}

/// Analyzes an opening `GameState` (typically at 3, 4, or 5 stones) for shallow forced-win traps
/// using bounded VCF/VCT solvers and returns an explainable swap recommendation.
pub fn inspect_opening_traps(state: &GameState) -> OpeningTrapReport {
    let mut board_b: Board = state.board.clone();
    let mut board_w: Board = state.board.clone();
    let n = state.profile.board_size;

    let b_vcf = solve_vcf(
        "trap-b-vcf",
        &mut board_b,
        &state.profile,
        "opening-trap",
        Color::Black,
        VcfLimits {
            max_depth: 9,
            max_nodes: 3_000,
            time_limit_ms: 80,
        },
    );
    let b_vcf_win = match b_vcf.status {
        ProofStatus::ProvedWin { winning_move, .. } => winning_move,
        _ => None,
    };

    let b_vct_win = if b_vcf_win.is_some() {
        b_vcf_win
    } else {
        let b_vct = solve_vct(
            "trap-b-vct",
            &mut board_b,
            &state.profile,
            "opening-trap",
            Color::Black,
            VctLimits {
                max_depth: 5,
                vcf_leaf_depth: 7,
                max_nodes: 4_000,
                time_limit_ms: 120,
            },
        );
        match b_vct.status {
            ProofStatus::ProvedWin { winning_move, .. } => winning_move,
            _ => None,
        }
    };

    let w_vcf = solve_vcf(
        "trap-w-vcf",
        &mut board_w,
        &state.profile,
        "opening-trap",
        Color::White,
        VcfLimits {
            max_depth: 9,
            max_nodes: 3_000,
            time_limit_ms: 80,
        },
    );
    let w_vcf_win = match w_vcf.status {
        ProofStatus::ProvedWin { winning_move, .. } => winning_move,
        _ => None,
    };

    let (recommended_swap, explanation) = if let Some(mv) = b_vcf_win {
        (
            SwapDecision::TakeBlack,
            format!(
                "Black holds an immediate forced VCF trap starting at {}. Take Black immediately.",
                mv.to_algebraic(n)
            ),
        )
    } else if let Some(mv) = b_vct_win {
        (
            SwapDecision::TakeBlack,
            format!(
                "Black holds a sharp VCT attack via {}. Taking Black punishes an over-aggressive opening.",
                mv.to_algebraic(n)
            ),
        )
    } else if let Some(mv) = w_vcf_win {
        (
            SwapDecision::TakeWhite,
            format!(
                "White already has a decisive counter-VCF at {}. Swap to White.",
                mv.to_algebraic(n)
            ),
        )
    } else if matches!(state.phase, OpeningPhase::Swap2FirstChoice) {
        (
            SwapDecision::PlaceTwoMore,
            "Neither side holds an immediate shallow VCF/VCT trap; placing 2 more stones keeps flexibility."
                .to_string(),
        )
    } else {
        (
            SwapDecision::TakeWhite,
            "No shallow forced tactical trap detected; standard tempo evaluation applies.".to_string(),
        )
    };

    OpeningTrapReport {
        profile_slug: state.profile.slug.clone(),
        phase_label: state.phase.label().to_string(),
        black_has_forced_vcf: b_vcf_win.is_some(),
        black_has_forced_vct: b_vct_win.is_some(),
        white_has_forced_vcf: w_vcf_win.is_some(),
        key_trap_move: b_vcf_win.or(b_vct_win).or(w_vcf_win),
        recommended_swap,
        explanation,
    }
}
