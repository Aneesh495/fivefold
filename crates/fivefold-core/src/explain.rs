use serde::{Deserialize, Serialize};

use crate::coord::{Cell, Color, Coord, Direction};
use crate::opening::{GameState, OpeningPhase};
use crate::renju::{evaluate_black_move_renju, FoulKind};

/// Structured explanation of legality and tactical features at a specific board square.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellExplanation {
    pub coord: Coord,
    pub algebraic: String,
    pub is_legal: bool,
    pub status_code: String,
    pub headline: String,
    pub details: Vec<String>,
    pub foul: Option<FoulKind>,
    pub apparent_only_three: bool,
    pub win_precedence_override: bool,
    pub witness_coords: Vec<Coord>,
}

/// Produces a complete human- and machine-readable explanation for placing a stone at `coord`
/// in `state`.
pub fn explain_cell(state: &mut GameState, coord: Coord) -> CellExplanation {
    let n = state.profile.board_size;
    let alg = coord.to_algebraic(n);

    if coord.row >= n || coord.col >= n {
        return CellExplanation {
            coord,
            algebraic: alg.clone(),
            is_legal: false,
            status_code: "out_of_bounds".to_string(),
            headline: format!("{alg} is outside the {n}x{n} board"),
            details: vec![],
            foul: None,
            apparent_only_three: false,
            win_precedence_override: false,
            witness_coords: vec![],
        };
    }

    if state.phase.is_terminal() {
        return CellExplanation {
            coord,
            algebraic: alg.clone(),
            is_legal: false,
            status_code: "game_finished".to_string(),
            headline: format!("Game is already finished; {alg} cannot be played"),
            details: vec![],
            foul: None,
            apparent_only_three: false,
            win_precedence_override: false,
            witness_coords: vec![],
        };
    }

    if state.phase.is_choice_phase() {
        return CellExplanation {
            coord,
            algebraic: alg.clone(),
            is_legal: false,
            status_code: "opening_choice_required".to_string(),
            headline: format!("{} requires an opening decision before placing stones", state.phase.label()),
            details: vec![],
            foul: None,
            apparent_only_three: false,
            win_precedence_override: false,
            witness_coords: vec![],
        };
    }

    if let Cell::Stone(occ) = state.board.get(coord) {
        return CellExplanation {
            coord,
            algebraic: alg.clone(),
            is_legal: false,
            status_code: "occupied".to_string(),
            headline: format!("{alg} is already occupied by {}", occ.label()),
            details: vec![],
            foul: None,
            apparent_only_three: false,
            win_precedence_override: false,
            witness_coords: vec![],
        };
    }

    let center = state.center_coord();
    match state.phase {
        OpeningPhase::SoosyrvMove1Center if coord != center => {
            return CellExplanation {
                coord,
                algebraic: alg.clone(),
                is_legal: false,
                status_code: "soosyrv_center_required".to_string(),
                headline: format!(
                    "Soosyrv-8 move 1 must be played at center {}",
                    center.to_algebraic(n)
                ),
                details: vec![],
                foul: None,
                apparent_only_three: false,
                win_precedence_override: false,
                witness_coords: vec![center],
            };
        }
        OpeningPhase::SoosyrvMove2 if coord.chebyshev_dist(center) > 1 => {
            return CellExplanation {
                coord,
                algebraic: alg.clone(),
                is_legal: false,
                status_code: "soosyrv_3x3_required".to_string(),
                headline: format!("{alg} is outside the 3x3 box around {}", center.to_algebraic(n)),
                details: vec![],
                foul: None,
                apparent_only_three: false,
                win_precedence_override: false,
                witness_coords: vec![center],
            };
        }
        OpeningPhase::SoosyrvMove3 if coord.chebyshev_dist(center) > 2 => {
            return CellExplanation {
                coord,
                algebraic: alg.clone(),
                is_legal: false,
                status_code: "soosyrv_5x5_required".to_string(),
                headline: format!("{alg} is outside the 5x5 box around {}", center.to_algebraic(n)),
                details: vec![],
                foul: None,
                apparent_only_three: false,
                win_precedence_override: false,
                witness_coords: vec![center],
            };
        }
        _ => {}
    }

    let color = state.to_move_color.unwrap_or(Color::Black);
    if matches!(state.phase, OpeningPhase::NormalPlay)
        && state.profile.has_forbidden_moves(color)
        && color == Color::Black
    {
        let eval = evaluate_black_move_renju(&mut state.board, coord);
        let mut details = Vec::new();
        let mut witness = Vec::new();
        for dir in &eval.overline_axes {
            details.push(format!("Overline (6+ Black stones) on {} axis", dir.label()));
        }
        for (dir, cnt) in &eval.four_axes {
            details.push(format!("{cnt} four(s) on {} axis", dir.label()));
        }
        for dir in &eval.real_open_three_axes {
            details.push(format!("Real open three on {} axis (can legally promote to straight four)", dir.label()));
        }
        for (dir, promo, sub_foul) in &eval.rejected_three_promotions {
            witness.push(*promo);
            details.push(format!(
                "Apparent open three on {} axis is NOT a real three: promotion at {} triggers {}",
                dir.label(),
                promo.to_algebraic(n),
                sub_foul.label()
            ));
        }
        let apparent_only = !eval.apparent_only_three_axes.is_empty() && eval.is_legal;

        if !eval.is_legal {
            let foul = eval.foul.unwrap_or(FoulKind::DoubleThree);
            return CellExplanation {
                coord,
                algebraic: alg.clone(),
                is_legal: false,
                status_code: format!("forbidden_{:?}", foul).to_ascii_lowercase(),
                headline: format!("{alg} is forbidden for Black: {}", foul.label()),
                details,
                foul: Some(foul),
                apparent_only_three: false,
                win_precedence_override: false,
                witness_coords: witness,
            };
        }

        if eval.is_exact_five_win {
            let headline = if eval.win_precedence_override {
                format!("{alg} completes an exact 5-in-a-row and wins (win precedence overrides foul)")
            } else {
                format!("{alg} completes an exact 5-in-a-row and wins")
            };
            return CellExplanation {
                coord,
                algebraic: alg,
                is_legal: true,
                status_code: "winning_five".to_string(),
                headline,
                details,
                foul: None,
                apparent_only_three: false,
                win_precedence_override: eval.win_precedence_override,
                witness_coords: witness,
            };
        }

        if apparent_only {
            return CellExplanation {
                coord,
                algebraic: alg.clone(),
                is_legal: true,
                status_code: "legal_apparent_double_three".to_string(),
                headline: format!(
                    "{alg} is LEGAL for Black (apparent double-three resolved by recursive straight-four check)"
                ),
                details,
                foul: None,
                apparent_only_three: true,
                win_precedence_override: false,
                witness_coords: witness,
            };
        }

        return CellExplanation {
            coord,
            algebraic: alg.clone(),
            is_legal: true,
            status_code: "legal".to_string(),
            headline: format!("{alg} is legal for Black under {}", state.profile.slug),
            details,
            foul: None,
            apparent_only_three: false,
            win_precedence_override: false,
            witness_coords: witness,
        };
    }

    // Standard / Freestyle / White explanation.
    let summary = state.board.cell_summary(coord, color);
    let mut details = Vec::new();
    for dir in Direction::ALL {
        let p = summary.per_axis[dir.index()];
        if p != crate::patterns::LinePattern::None && p != crate::patterns::LinePattern::One {
            details.push(format!("{:?} on {} axis", p, dir.label()));
        }
    }
    let headline = if summary.fives > 0 {
        format!("{alg} completes a winning line for {}", color.label())
    } else if summary.overlines > 0 && state.profile.win_rule_for(color) == crate::profile::WinRule::ExactlyFive {
        format!(
            "{alg} is legal for {} but forms an overline (6+ stones do not win under {})",
            color.label(),
            state.profile.slug
        )
    } else {
        format!("{alg} is legal for {}", color.label())
    };

    CellExplanation {
        coord,
        algebraic: alg,
        is_legal: true,
        status_code: if summary.fives > 0 { "winning_five" } else { "legal" }.to_string(),
        headline,
        details,
        foul: None,
        apparent_only_three: false,
        win_precedence_override: false,
        witness_coords: vec![],
    }
}
