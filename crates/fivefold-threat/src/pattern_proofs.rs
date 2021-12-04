use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Color, Coord, RuleProfile, RuleProfileId};

use crate::certificate::{ProofCertificate, ProofStatus};
use crate::threat::analyze_threats;
use crate::vcf::{solve_vcf, VcfLimits};
use crate::vct::{solve_vct, VctLimits};

/// Curated tactical puzzle fixture pairing a board setup with expected proof verdict.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TacticalMotifTemplate {
    pub template_id: String,
    pub title: String,
    pub profile_id: RuleProfileId,
    pub attacker: Color,
    pub stones: Vec<(Coord, Color)>,
    pub expected_win: bool,
    pub expected_first_move: Option<Coord>,
    pub category_note: String,
}

/// Evaluates every built-in motif template against `solve_vcf` / `solve_vct` and returns
/// `(template_id, passed, certificate)` records.
pub fn run_motif_proof_benchmark() -> Vec<(String, bool, ProofCertificate)> {
    let templates = builtin_tactical_motif_templates();
    let mut results = Vec::with_capacity(templates.len());
    for tpl in templates {
        let profile = RuleProfile::from_id(tpl.profile_id);
        let mut board = match Board::for_profile(&profile) {
            Ok(b) => b,
            Err(_) => continue,
        };
        for &(coord, color) in &tpl.stones {
            let _ = board.place_stone(coord, color);
        }
        let vcf_cert = solve_vcf(
            &format!("{}-vcf", tpl.template_id),
            &mut board,
            &profile,
            "normal",
            tpl.attacker,
            VcfLimits {
                max_depth: 11,
                max_nodes: 15_000,
                time_limit_ms: 500,
            },
        );
        let cert = if matches!(vcf_cert.status, ProofStatus::ProvedWin { .. }) {
            vcf_cert
        } else {
            solve_vct(
                &format!("{}-vct", tpl.template_id),
                &mut board,
                &profile,
                "normal",
                tpl.attacker,
            VctLimits {
                max_depth: 5,
                vcf_leaf_depth: 9,
                max_nodes: 25_000,
                time_limit_ms: 2_000,
            },
            )
        };
        let passed = match &cert.status {
            ProofStatus::ProvedWin { winning_move, .. } => {
                tpl.expected_win
                    && tpl
                        .expected_first_move
                        .map_or(true, |m| *winning_move == Some(m))
            }
            _ => !tpl.expected_win,
        };
        results.push((tpl.template_id, passed, cert));
    }
    results
}

/// Canonical library of cross-profile tactical motifs (4x4, 4x3, straight-four, Renju foul traps,
/// small-board forced wins, and blocked counter-threats).
pub fn builtin_tactical_motif_templates() -> Vec<TacticalMotifTemplate> {
    vec![
        TacticalMotifTemplate {
            template_id: "motif-straight4-win".to_string(),
            title: "Immediate Straight-Four Fork (Standard Swap2)".to_string(),
            profile_id: RuleProfileId::StandardSwap2,
            attacker: Color::White,
            stones: vec![
                (Coord::new(7, 5), Color::White),
                (Coord::new(7, 6), Color::White),
                (Coord::new(7, 8), Color::White),
                (Coord::new(5, 5), Color::Black),
                (Coord::new(6, 5), Color::Black),
            ],
            expected_win: true,
            expected_first_move: Some(Coord::new(7, 7)),
            category_note: "Forming an open four creates two disjoint five threats simultaneously.".to_string(),
        },
        TacticalMotifTemplate {
            template_id: "motif-cross-4x3-renju".to_string(),
            title: "Renju 4x3 Cross Legal Win for Black".to_string(),
            profile_id: RuleProfileId::RenjuRifDirect,
            attacker: Color::Black,
            stones: vec![
                (Coord::new(7, 5), Color::Black),
                (Coord::new(7, 6), Color::Black),
                (Coord::new(7, 8), Color::Black),
                (Coord::new(7, 9), Color::White),
                (Coord::new(5, 7), Color::Black),
                (Coord::new(6, 7), Color::Black),
                (Coord::new(10, 10), Color::White),
            ],
            expected_win: true,
            expected_first_move: Some(Coord::new(7, 7)),
            category_note: "H8 builds a closed four horizontally and open three vertically (legal in Renju).".to_string(),
        },
        TacticalMotifTemplate {
            template_id: "motif-two-step-vcf-bridge".to_string(),
            title: "Two-Step Chained Closed-Four into Straight-Four".to_string(),
            profile_id: RuleProfileId::Freestyle15,
            attacker: Color::Black,
            stones: vec![
                // Horizontal four-threat at H8 -> I8 forced by G8? Place F8,G8,H8 + white D8? No: C8(W) D8(B) E8(B) F8(B) -> forcing G8? Wait: use diagonal bridge!
                (Coord::new(7, 4), Color::White),
                (Coord::new(7, 5), Color::Black),
                (Coord::new(7, 6), Color::Black),
                (Coord::new(7, 7), Color::Black),
                (Coord::new(5, 8), Color::Black),
                (Coord::new(6, 8), Color::Black),
                (Coord::new(8, 8), Color::Black),
                (Coord::new(4, 8), Color::White),
            ],
            expected_win: true,
            expected_first_move: None,
            category_note: "H8-I8 intersection builds chained fours forcing unique replies into double-four.".to_string(),
        },
        TacticalMotifTemplate {
            template_id: "motif-renju-4x4-illegal-for-black".to_string(),
            title: "Renju Black 4x4 Blocked (Attacker Has No Legal Win)".to_string(),
            profile_id: RuleProfileId::RenjuRifDirect,
            attacker: Color::Black,
            stones: vec![
                (Coord::new(7, 5), Color::Black),
                (Coord::new(7, 6), Color::Black),
                (Coord::new(7, 8), Color::Black),
                (Coord::new(7, 9), Color::White),
                (Coord::new(5, 7), Color::Black),
                (Coord::new(6, 7), Color::Black),
                (Coord::new(8, 7), Color::Black),
                (Coord::new(9, 7), Color::White),
                (Coord::new(7, 4), Color::White),
                (Coord::new(4, 7), Color::White),
            ],
            expected_win: false,
            expected_first_move: None,
            category_note: "Single intersection completes a 4x4, which is illegal for Black in Renju.".to_string(),
        },
        TacticalMotifTemplate {
            template_id: "motif-9x9-open-three-vct".to_string(),
            title: "9x9 Exact-5 Double-Three VCT Fork".to_string(),
            profile_id: RuleProfileId::SmallExact5_9,
            attacker: Color::Black,
            stones: vec![
                (Coord::new(4, 2), Color::Black),
                (Coord::new(4, 3), Color::Black),
                (Coord::new(2, 4), Color::Black),
                (Coord::new(3, 4), Color::Black),
                (Coord::new(0, 0), Color::White),
                (Coord::new(8, 8), Color::White),
            ],
            expected_win: true,
            expected_first_move: Some(Coord::new(4, 4)),
            category_note: "E5 creates simultaneous open threes on row 5 and col E, winning by VCT on 9x9 Exact-5.".to_string(),
        },
        TacticalMotifTemplate {
            template_id: "motif-defender-counterfive-refutes-vcf".to_string(),
            title: "Opponent Immediate Five Guard Blocks Slow Attack".to_string(),
            profile_id: RuleProfileId::Freestyle15,
            attacker: Color::Black,
            stones: vec![
                (Coord::new(2, 2), Color::White),
                (Coord::new(2, 3), Color::White),
                (Coord::new(2, 4), Color::White),
                (Coord::new(2, 5), Color::White),
                (Coord::new(7, 6), Color::Black),
                (Coord::new(7, 7), Color::Black),
            ],
            expected_win: false,
            expected_first_move: None,
            category_note: "White holds an immediate five threat at G13/A13, invalidating slow non-forcing Black moves.".to_string(),
        },
    ]
}

/// Summarizes overlapping defenses and tactical threat dependencies for any board position.
pub fn summarize_position_tactics(
    board: &Board,
    profile: &RuleProfile,
    attacker: Color,
) -> (usize, usize, Option<Coord>) {
    let mut b = board.clone();
    let ta = analyze_threats(&mut b, profile, attacker);
    let best_defense = ta.overlapping_defenses.first().map(|d| d.coord);
    (
        ta.attacker_threats.len(),
        ta.dependencies.len(),
        best_defense,
    )
}
