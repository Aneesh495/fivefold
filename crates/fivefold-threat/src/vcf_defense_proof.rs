use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Cell, Color, Coord, RuleProfile};

use crate::certificate::ProofStatus;
use crate::threat::{analyze_threats, is_legal_stone, ThreatCategory};
use crate::vcf::{solve_vcf, VcfLimits};

/// Verdict evaluating a single defensive candidate against attacker's VCF threat space.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefenseSurvivalResult {
    pub candidate: Coord,
    pub algebraic: String,
    pub creates_immediate_win: bool,
    pub creates_counter_four: bool,
    pub blocks_existing_fours: bool,
    pub survives_attacker_vcf: bool,
    pub refuting_attacker_move: Option<Coord>,
}

/// Complete defensive survival analysis listing which legal defender moves withstand VCF.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefenseSuiteReport {
    pub defender: Color,
    pub attacker: Color,
    pub defender_already_winning: bool,
    pub surviving_moves: Vec<Coord>,
    pub refuted_moves: Vec<Coord>,
    pub entries: Vec<DefenseSurvivalResult>,
}

/// Evaluates top legal candidate moves for `defender` and checks whether each survives a bounded
/// VCF proof attempt by `attacker` after the defensive move is played.
pub fn verify_defensive_candidates_against_vcf(
    board: &mut Board,
    profile: &RuleProfile,
    defender: Color,
    vcf_depth: usize,
    max_candidates: usize,
) -> DefenseSuiteReport {
    let attacker = defender.opponent();
    let n = board.size();
    let def_ta = analyze_threats(board, profile, defender);
    let att_ta = analyze_threats(board, profile, attacker);

    let defender_already_winning = def_ta
        .attacker_threats
        .iter()
        .any(|t| t.category == ThreatCategory::ImmediateFive);

    // Collect relevant candidates: defender threats + overlapping blocks + nearby high-score cells.
    let mut pool: Vec<(Coord, i32)> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for t in &def_ta.attacker_threats {
        if seen.insert(t.gain_square) {
            pool.push((t.gain_square, t.tempo_priority + 50_000));
        }
    }
    for d in &att_ta.overlapping_defenses {
        if d.is_legal_for_defender && seen.insert(d.coord) {
            pool.push((d.coord, (d.threats_blocked as i32) * 8_000 + 20_000));
        }
    }
    let masks = board.compute_move_masks();
    for coord in masks.neighborhood_r2 {
        if board.get(coord) == Cell::Empty
            && is_legal_stone(board, profile, defender, coord)
            && seen.insert(coord)
        {
            let s = board.cell_summary(coord, attacker).score as i32
                + board.cell_summary(coord, defender).score as i32;
            pool.push((coord, s));
        }
    }

    pool.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    if max_candidates > 0 && pool.len() > max_candidates {
        pool.truncate(max_candidates);
    }

    let mut entries = Vec::with_capacity(pool.len());
    let mut surviving_moves = Vec::new();
    let mut refuted_moves = Vec::new();

    let att_has_immediate_five = att_ta
        .attacker_threats
        .iter()
        .any(|t| t.category == ThreatCategory::ImmediateFive);

    for (coord, _) in pool {
        if !is_legal_stone(board, profile, defender, coord) {
            continue;
        }
        let def_summary = board.cell_summary(coord, defender);
        let creates_counter_four =
            def_summary.open_fours > 0 || def_summary.closed_fours > 0 || def_summary.fives > 0;
        if board.place_stone(coord, defender).is_err() {
            continue;
        }
        let creates_immediate_win = board.is_winning_move(coord, defender);
        let after_att_ta = analyze_threats(board, profile, attacker);
        let still_has_immediate_five = after_att_ta
            .attacker_threats
            .iter()
            .any(|t| t.category == ThreatCategory::ImmediateFive);
        let blocks_existing_fours = !att_has_immediate_five || !still_has_immediate_five;

        let (survives, refutation) = if creates_immediate_win {
            (true, None)
        } else if still_has_immediate_five {
            let mv = after_att_ta
                .attacker_threats
                .iter()
                .find(|t| t.category == ThreatCategory::ImmediateFive)
                .map(|t| t.gain_square);
            (false, mv)
        } else {
            let vcf = solve_vcf(
                "def-survival-vcf",
                board,
                profile,
                "normal",
                attacker,
                VcfLimits {
                    max_depth: vcf_depth,
                    max_nodes: 3_500,
                    time_limit_ms: 90,
                },
            );
            match vcf.status {
                ProofStatus::ProvedWin { winning_move, .. } => (false, winning_move),
                _ => (true, None),
            }
        };

        let _ = board.remove_stone(coord);
        if survives {
            surviving_moves.push(coord);
        } else {
            refuted_moves.push(coord);
        }
        entries.push(DefenseSurvivalResult {
            candidate: coord,
            algebraic: coord.to_algebraic(n),
            creates_immediate_win,
            creates_counter_four,
            blocks_existing_fours,
            survives_attacker_vcf: survives,
            refuting_attacker_move: refutation,
        });
    }

    DefenseSuiteReport {
        defender,
        attacker,
        defender_already_winning,
        surviving_moves,
        refuted_moves,
        entries,
    }
}
