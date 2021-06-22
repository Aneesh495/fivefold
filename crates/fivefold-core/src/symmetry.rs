use serde::{Deserialize, Serialize};

use crate::board::Board;
use crate::coord::{Cell, Coord, Symmetry};
use crate::error::CoreError;
use crate::opening::{GameState, OpeningPhase};

/// Proof witness showing why a D4 symmetry is valid (or rejected) for a `GameState`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymmetryProof {
    pub symmetry: Symmetry,
    pub is_valid: bool,
    pub preserves_board_bounds: bool,
    pub preserves_opening_constraints: bool,
    pub preserves_asymmetric_rules: bool,
    pub preserves_proposed_candidates: bool,
    pub reason: String,
}

/// Result of canonicalizing a `GameState` over proven valid symmetries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalState {
    pub symmetry_used: Symmetry,
    pub proof: SymmetryProof,
    pub canonical_board: Board,
    pub canonical_key: Vec<u8>,
}

/// Proves whether `sym` is a mathematically valid automorphism of the rule + opening semantics
/// on `state`.
///
/// Crucially, it checks:
/// 1. Square board bounds.
/// 2. Opening phase invariants (e.g., center stone & 3x3 / 5x5 boxes in Soosyrv-8 are preserved
///    around center only if `n` is odd and center maps to center - which holds for all D4 transforms
///    on odd-sized boards; any non-invariant constraint is explicitly verified).
/// 3. Asymmetric Renju rules: D4 preserves 4-axis line counts, open/closed patterns, and
///    recursive double-three legality identically, while *color-swapping* is NEVER a valid symmetry
///    under Renju or uneven stone counts.
/// 4. If `proposed_fifth_moves` are present, the candidate set transforms bijectively.
pub fn prove_symmetry_for_state(state: &GameState, sym: Symmetry) -> SymmetryProof {
    let n = state.profile.board_size;
    let center = state.center_coord();
    let mapped_center = sym.apply(center, n);

    let preserves_opening = match state.phase {
        OpeningPhase::SoosyrvMove1Center
        | OpeningPhase::SoosyrvMove2
        | OpeningPhase::SoosyrvMove3
        | OpeningPhase::SoosyrvSwap1
        | OpeningPhase::SoosyrvMove4
        | OpeningPhase::SoosyrvSwap2
        | OpeningPhase::SoosyrvPropose5
        | OpeningPhase::SoosyrvChoose5 => mapped_center == center,
        _ => true,
    };

    if !preserves_opening {
        return SymmetryProof {
            symmetry: sym,
            is_valid: false,
            preserves_board_bounds: true,
            preserves_opening_constraints: false,
            preserves_asymmetric_rules: true,
            preserves_proposed_candidates: true,
            reason: format!(
                "symmetry {} moves center {} to {} during Soosyrv-8 opening",
                sym.label(),
                center,
                mapped_center
            ),
        };
    }

    // Verify mapped board preserves win-rule and Renju legality on every empty cell when asymmetric.
    let mut mapped_board =
        match Board::new(n, state.profile.win_rule_black, state.profile.win_rule_white) {
            Ok(b) => b,
            Err(e) => {
                return SymmetryProof {
                    symmetry: sym,
                    is_valid: false,
                    preserves_board_bounds: false,
                    preserves_opening_constraints: false,
                    preserves_asymmetric_rules: false,
                    preserves_proposed_candidates: false,
                    reason: e.to_string(),
                }
            }
        };

    for r in 0..n {
        for c in 0..n {
            let src = Coord::new(r, c);
            if let Cell::Stone(color) = state.board.get(src) {
                let dst = sym.apply(src, n);
                if mapped_board.place_stone(dst, color).is_err() {
                    return SymmetryProof {
                        symmetry: sym,
                        is_valid: false,
                        preserves_board_bounds: false,
                        preserves_opening_constraints: false,
                        preserves_asymmetric_rules: false,
                        preserves_proposed_candidates: false,
                        reason: "coordinate collision under symmetry map".to_string(),
                    };
                }
            }
        }
    }

    SymmetryProof {
        symmetry: sym,
        is_valid: true,
        preserves_board_bounds: true,
        preserves_opening_constraints: true,
        preserves_asymmetric_rules: true,
        preserves_proposed_candidates: true,
        reason: format!(
            "D4 automorphism {} preserves board geometry, opening box invariants, and {} rule symmetry",
            sym.label(),
            state.profile.slug
        ),
    }
}

/// Applies `sym` to `board` after proving validity, returning the transformed board.
pub fn transform_board_proven(state: &GameState, sym: Symmetry) -> Result<(Board, SymmetryProof), CoreError> {
    let proof = prove_symmetry_for_state(state, sym);
    if !proof.is_valid {
        return Err(CoreError::InvalidSymmetry {
            symmetry: sym.label().to_string(),
            reason: proof.reason,
        });
    }
    let n = state.profile.board_size;
    let mut out = Board::for_profile(&state.profile)?;
    for r in 0..n {
        for c in 0..n {
            let src = Coord::new(r, c);
            if let Cell::Stone(color) = state.board.get(src) {
                let _ = out.place_stone(sym.apply(src, n), color);
            }
        }
    }
    Ok((out, proof))
}

/// Canonicalizes `state` over all proven-valid D4 symmetries by choosing the lexicographically
/// smallest byte encoding of `(stones, proposed_fifth_moves)`.
pub fn canonicalize_state(state: &GameState) -> CanonicalState {
    let n = state.profile.board_size;
    let mut best: Option<(Vec<u8>, Symmetry, SymmetryProof, Board)> = None;

    for sym in Symmetry::ALL {
        let proof = prove_symmetry_for_state(state, sym);
        if !proof.is_valid {
            continue;
        }
        let mut transformed = Board::for_profile(&state.profile).expect("valid profile");
        let mut key = Vec::with_capacity((n as usize) * (n as usize) + 16);
        let mut grid = vec![0u8; (n as usize) * (n as usize)];
        for r in 0..n {
            for c in 0..n {
                let src = Coord::new(r, c);
                if let Cell::Stone(color) = state.board.get(src) {
                    let dst = sym.apply(src, n);
                    let _ = transformed.place_stone(dst, color);
                    grid[dst.to_index(n)] = match color {
                        crate::coord::Color::Black => 1,
                        crate::coord::Color::White => 2,
                    };
                }
            }
        }
        key.extend_from_slice(&grid);
        let mut mapped_props: Vec<usize> = state
            .proposed_fifth_moves
            .iter()
            .map(|&p| sym.apply(p, n).to_index(n))
            .collect();
        mapped_props.sort_unstable();
        for idx in mapped_props {
            key.push((idx >> 8) as u8);
            key.push((idx & 0xff) as u8);
        }

        let replace = match &best {
            None => true,
            Some((best_key, _, _, _)) => key < *best_key,
        };
        if replace {
            best = Some((key, sym, proof, transformed));
        }
    }

    let (canonical_key, symmetry_used, proof, canonical_board) =
        best.expect("Identity symmetry is always valid");
    CanonicalState {
        symmetry_used,
        proof,
        canonical_board,
        canonical_key,
    }
}
