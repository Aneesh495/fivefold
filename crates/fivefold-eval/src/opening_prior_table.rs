use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Cell, Color, Coord, OpeningProtocol, RuleProfile};

use crate::classical::evaluate_classical;
use crate::model::PolicyValueNet;

/// Prior evaluation entry produced by evaluating candidate opening placements under classical
/// + learned blending for Swap2/Soosyrv-8 opening decisions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OpeningChoicePrior {
    pub coord: Coord,
    pub algebraic: String,
    pub classical_eval_for_black_cp: i32,
    pub learned_value_for_black: f32,
    pub blended_score_cp: i32,
    pub balance_deviation_from_zero: i32,
}

/// Ranked opening suite evaluation recommending both strongest Black continuation and most
/// balanced fairness moves (critical for Soosyrv-8 5th-move proposals and Swap2 +2 placements).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OpeningBalanceTable {
    pub profile_slug: String,
    pub protocol: OpeningProtocol,
    pub top_aggressive_for_black: Vec<OpeningChoicePrior>,
    pub most_balanced_proposals: Vec<OpeningChoicePrior>,
}

/// Evaluates up to `max_candidates` empty center-box squares on `board` for Black's next
/// opening placement, ranking both aggressive tactical power and zero-sum fairness balance.
pub fn evaluate_opening_balance_table(
    board: &mut Board,
    profile: &RuleProfile,
    model: Option<&PolicyValueNet>,
    max_candidates: usize,
) -> OpeningBalanceTable {
    let n = board.size();
    let mid = n / 2;
    let masks = board.compute_move_masks();

    let mut cands: Vec<Coord> = masks
        .neighborhood_r2
        .into_iter()
        .filter(|&c| {
            let dr = (i16::from(c.row) - i16::from(mid)).abs();
            let dc = (i16::from(c.col) - i16::from(mid)).abs();
            board.get(c) == Cell::Empty && dr <= 3 && dc <= 3
        })
        .collect();

    if cands.is_empty() {
        for r in 0..n {
            for c in 0..n {
                let coord = Coord::new(r, c);
                if board.get(coord) == Cell::Empty {
                    cands.push(coord);
                }
            }
        }
    }

    let mut rows = Vec::with_capacity(cands.len());
    for coord in cands {
        if board.place_stone(coord, Color::Black).is_err() {
            continue;
        }
        // After placing Black, evaluate from White's viewpoint and negate so + = good for Black.
        let ev_w = evaluate_classical(board, profile, Color::White);
        let black_cp = -ev_w.total_cp;
        let learned_val_b = if let Some(m) = model {
            let bf = crate::features::extract_board_features(board, profile, Color::White);
            -m.forward_value(&bf)
        } else {
            (black_cp as f32 / 1200.0).clamp(-1.0, 1.0)
        };
        let _ = board.remove_stone(coord);

        let blended = ((black_cp as f32) * 0.75 + (learned_val_b * 400.0) * 0.25) as i32;
        rows.push(OpeningChoicePrior {
            coord,
            algebraic: coord.to_algebraic(n),
            classical_eval_for_black_cp: black_cp,
            learned_value_for_black: learned_val_b,
            blended_score_cp: blended,
            balance_deviation_from_zero: blended.abs(),
        });
    }

    let mut top_aggressive = rows.clone();
    top_aggressive.sort_by(|a, b| {
        b.blended_score_cp
            .cmp(&a.blended_score_cp)
            .then_with(|| a.coord.cmp(&b.coord))
    });
    if max_candidates > 0 && top_aggressive.len() > max_candidates {
        top_aggressive.truncate(max_candidates);
    }

    let mut most_balanced = rows;
    most_balanced.sort_by(|a, b| {
        a.balance_deviation_from_zero
            .cmp(&b.balance_deviation_from_zero)
            .then_with(|| a.coord.cmp(&b.coord))
    });
    if max_candidates > 0 && most_balanced.len() > max_candidates {
        most_balanced.truncate(max_candidates);
    }

    OpeningBalanceTable {
        profile_slug: profile.slug.clone(),
        protocol: profile.opening_protocol,
        top_aggressive_for_black: top_aggressive,
        most_balanced_proposals: most_balanced,
    }
}
