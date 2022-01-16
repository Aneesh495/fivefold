use serde::{Deserialize, Serialize};

use fivefold_core::{evaluate_black_move_renju, Board, Cell, Color, Coord, RuleProfile};

use crate::threat::{analyze_threats, ThreatCategory};

/// Single square entry inside a bidirectional tactical heatmap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreatHeatCell {
    pub coord: Coord,
    pub algebraic: String,
    pub black_potential: i32,
    pub white_potential: i32,
    pub net_heat: i32,
    pub combined_urgency: i32,
    pub black_forbidden: bool,
    pub primary_category_black: Option<ThreatCategory>,
    pub primary_category_white: Option<ThreatCategory>,
}

/// Complete board threat-field summary highlighting hot offensive & defensive intersections.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreatHeatmapReport {
    pub board_size: u8,
    pub profile_slug: String,
    pub hot_squares: Vec<ThreatHeatCell>,
    pub total_black_urgency: i32,
    pub total_white_urgency: i32,
    pub critical_contested_squares: Vec<Coord>,
}

/// Computes a sorted tactical heatmap across all empty squares on `board` under `profile`.
pub fn compute_threat_heatmap(
    board: &mut Board,
    profile: &RuleProfile,
    max_cells: usize,
) -> ThreatHeatmapReport {
    let n = board.size();
    let black_ta = analyze_threats(board, profile, Color::Black);
    let white_ta = analyze_threats(board, profile, Color::White);

    let black_map: std::collections::HashMap<Coord, ThreatCategory> = black_ta
        .attacker_threats
        .iter()
        .map(|t| (t.gain_square, t.category))
        .collect();
    let white_map: std::collections::HashMap<Coord, ThreatCategory> = white_ta
        .attacker_threats
        .iter()
        .map(|t| (t.gain_square, t.category))
        .collect();

    let check_renju_black = profile.has_forbidden_moves(Color::Black);
    let mut cells = Vec::new();
    let mut total_black_urgency = 0i32;
    let mut total_white_urgency = 0i32;
    let mut contested = Vec::new();

    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if board.get(coord) != Cell::Empty {
                continue;
            }
            let b_score_raw = board.cell_summary(coord, Color::Black).score;
            let w_score_raw = board.cell_summary(coord, Color::White).score;
            let b_forb = check_renju_black && !evaluate_black_move_renju(board, coord).is_legal;

            let b_pot = if b_forb {
                -50
            } else {
                let bonus = black_map.get(&coord).map_or(0, |cat| match cat {
                    ThreatCategory::ImmediateFive => 5000,
                    ThreatCategory::StraightFour => 2500,
                    ThreatCategory::DoubleFour => 2200,
                    ThreatCategory::DoubleThree => 900,
                    ThreatCategory::ClosedFour => 450,
                    ThreatCategory::OpenThree => 320,
                });
                (b_score_raw.min(10_000) as i32) + bonus
            };

            let w_bonus = white_map.get(&coord).map_or(0, |cat| match cat {
                ThreatCategory::ImmediateFive => 5000,
                ThreatCategory::StraightFour => 2500,
                ThreatCategory::DoubleFour => 2200,
                ThreatCategory::DoubleThree => 900,
                ThreatCategory::ClosedFour => 450,
                ThreatCategory::OpenThree => 320,
            });
            let w_pot = (w_score_raw.min(10_000) as i32) + w_bonus;

            if b_pot <= 0 && w_pot <= 0 && !b_forb {
                continue;
            }

            if b_pot > 0 {
                total_black_urgency += b_pot;
            }
            if w_pot > 0 {
                total_white_urgency += w_pot;
            }
            let combined_urgency = b_pot.max(0) + w_pot.max(0);
            if b_pot >= 200 && w_pot >= 200 {
                contested.push(coord);
            }

            cells.push(ThreatHeatCell {
                coord,
                algebraic: coord.to_algebraic(n),
                black_potential: b_pot,
                white_potential: w_pot,
                net_heat: b_pot - w_pot,
                combined_urgency,
                black_forbidden: b_forb,
                primary_category_black: black_map.get(&coord).copied(),
                primary_category_white: white_map.get(&coord).copied(),
            });
        }
    }

    cells.sort_by(|a, b| {
        b.combined_urgency
            .cmp(&a.combined_urgency)
            .then_with(|| a.coord.cmp(&b.coord))
    });
    if max_cells > 0 && cells.len() > max_cells {
        cells.truncate(max_cells);
    }

    ThreatHeatmapReport {
        board_size: n,
        profile_slug: profile.slug.clone(),
        hot_squares: cells,
        total_black_urgency,
        total_white_urgency,
        critical_contested_squares: contested,
    }
}
