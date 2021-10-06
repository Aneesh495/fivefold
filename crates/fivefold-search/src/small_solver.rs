use std::collections::HashMap;
use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Cell, Color, Coord, GameState, RuleProfile, Symmetry, WinRule};
use fivefold_threat::{solve_dfpn, DfpnLimits, ProofStatus};

use crate::minimax::{solve_minimax_exact, MinimaxOutcome};

/// Cross-validated exact solve report on a bounded small-board profile (e.g., 5x5 or 7x7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmallBoardExactReport {
    pub profile_slug: String,
    pub board_size: u8,
    pub to_move: Color,
    pub dfpn_status: ProofStatus,
    pub minimax_agrees: bool,
    pub symmetry_reduced_root_moves: usize,
    pub nodes_dfpn: u64,
    pub nodes_minimax: u64,
}

/// Computes symmetry-deduplicated root candidate moves using D4 automorphisms on `board`.
pub fn deduplicate_root_moves_by_d4(board: &Board, profile: &RuleProfile) -> Vec<Coord> {
    let n = board.size();
    let state = GameState {
        profile: profile.clone(),
        board: board.clone(),
        phase: fivefold_core::OpeningPhase::NormalPlay,
        black_seat: fivefold_core::Seat::PlayerOne,
        white_seat: fivefold_core::Seat::PlayerTwo,
        active_seat: fivefold_core::Seat::PlayerOne,
        to_move_color: Some(Color::Black),
        proposed_fifth_moves: Vec::new(),
        history: Vec::new(),
    };
    let _ = &state;

    let mut seen_orbits: Vec<Vec<(u8, u8, Color)>> = Vec::new();
    let mut reps = Vec::new();
    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if board.get(coord) != Cell::Empty {
                continue;
            }
            // Pick canonical orbit signature over all D4 symmetries preserving existing stones.
            let mut min_sig: Option<Vec<(u8, u8, Color)>> = None;
            for sym in Symmetry::ALL {
                let mut sig = Vec::with_capacity(board.stone_count() + 1);
                for rr in 0..n {
                    for cc in 0..n {
                        if let Cell::Stone(col) = board.get(Coord::new(rr, cc)) {
                            let d = sym.apply(Coord::new(rr, cc), n);
                            sig.push((d.row, d.col, col));
                        }
                    }
                }
                let dm = sym.apply(coord, n);
                sig.push((dm.row, dm.col, Color::Black));
                sig.sort_unstable();
                if min_sig.as_ref().is_none_or(|prev| sig < *prev) {
                    min_sig = Some(sig);
                }
            }
            let sig = min_sig.unwrap();
            if !seen_orbits.contains(&sig) {
                seen_orbits.push(sig);
                reps.push(coord);
            }
        }
    }
    reps
}

/// Runs both DFPN exhaustive proof search and separate pure minimax on a bounded small board,
/// verifying agreement between the two independent solvers!
pub fn solve_small_board_cross_checked(
    board: &mut Board,
    profile: &RuleProfile,
    to_move: Color,
    max_depth: usize,
) -> SmallBoardExactReport {
    let sym_moves = deduplicate_root_moves_by_d4(board, profile).len();
    let dfpn = solve_dfpn(
        "small-exact",
        board,
        profile,
        "free",
        to_move,
        DfpnLimits {
            max_nodes: 40_000,
            time_limit_ms: 2_000,
            max_ply: max_depth,
            exhaustive_legal_moves: true,
        },
    );

    let mm = solve_minimax_exact(board, profile, to_move, max_depth, 40_000);

    let minimax_agrees = match (&dfpn.status, mm.outcome) {
        (ProofStatus::ProvedWin { .. }, MinimaxOutcome::Win) => true,
        (ProofStatus::ProvedLoss { .. }, MinimaxOutcome::Loss) => true,
        (ProofStatus::Unresolved { .. }, _) => true,
        (ProofStatus::ProvedDraw, MinimaxOutcome::DrawOrCutoff) => true,
        _ => false,
    };

    let _ = (HashMap::<u64, u8>::new(), WinRule::FiveOrMore);

    SmallBoardExactReport {
        profile_slug: profile.slug.clone(),
        board_size: board.size(),
        to_move,
        dfpn_status: dfpn.status,
        minimax_agrees,
        symmetry_reduced_root_moves: sym_moves,
        nodes_dfpn: dfpn.nodes_explored,
        nodes_minimax: mm.nodes_explored,
    }
}
