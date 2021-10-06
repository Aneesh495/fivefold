use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Cell, Color, Coord, RuleProfile, WinRule};
use fivefold_eval::evaluate_classical;
use fivefold_threat::{analyze_threats, is_legal_stone, ThreatCategory};

const QUIESCENCE_MATE: i32 = 90_000;

/// Telemetry collected during tactical threat-quiescence search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuiescenceReport {
    pub score_cp: i32,
    pub nodes_visited: u64,
    pub max_extension_ply: usize,
    pub forcing_line: Vec<Coord>,
}

/// Runs a bounded forcing-threat quiescence search at leaf positions:
/// extends along immediate 5s, StraightFours, DoubleFours, and ClosedFours (with forced reply)
/// so horizon effects do not mis-score forcing tactical chains.
pub fn search_threat_quiescence(
    board: &mut Board,
    profile: &RuleProfile,
    to_move: Color,
    max_ply: usize,
) -> QuiescenceReport {
    let mut nodes = 0u64;
    let mut max_depth_hit = 0usize;
    let mut line = Vec::new();
    let score_cp = quiesce_rec(
        board,
        profile,
        to_move,
        0,
        max_ply,
        -QUIESCENCE_MATE - 100,
        QUIESCENCE_MATE + 100,
        &mut nodes,
        &mut max_depth_hit,
        &mut line,
    );
    QuiescenceReport {
        score_cp,
        nodes_visited: nodes,
        max_extension_ply: max_depth_hit,
        forcing_line: line,
    }
}

#[allow(clippy::too_many_arguments)]
fn quiesce_rec(
    board: &mut Board,
    profile: &RuleProfile,
    to_move: Color,
    ply: usize,
    max_ply: usize,
    mut alpha: i32,
    beta: i32,
    nodes: &mut u64,
    max_depth_hit: &mut usize,
    pv: &mut Vec<Coord>,
) -> i32 {
    *nodes += 1;
    if ply > *max_depth_hit {
        *max_depth_hit = ply;
    }

    let stand_pat = evaluate_classical(board, profile, to_move).total_cp;
    if ply >= max_ply {
        return stand_pat;
    }

    let n = board.size();
    let own_rule = profile.win_rule_for(to_move);
    let opp = to_move.opponent();
    let opp_rule = profile.win_rule_for(opp);

    // 1. Check immediate win for `to_move`.
    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if board.get(coord) == Cell::Empty {
                let s = board.cell_summary(coord, to_move);
                if (s.fives > 0 || (own_rule == WinRule::FiveOrMore && s.overlines > 0))
                    && is_legal_stone(board, profile, to_move, coord)
                {
                    pv.clear();
                    pv.push(coord);
                    return QUIESCENCE_MATE - (ply as i32);
                }
            }
        }
    }

    // 2. If opponent has an immediate 5-threat, `to_move` MUST block (cannot stand pat!).
    let mut opp_fives = Vec::new();
    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if board.get(coord) == Cell::Empty {
                let s = board.cell_summary(coord, opp);
                if (s.fives > 0 || (opp_rule == WinRule::FiveOrMore && s.overlines > 0))
                    && is_legal_stone(board, profile, opp, coord)
                {
                    opp_fives.push(coord);
                }
            }
        }
    }

    if opp_fives.len() >= 2 {
        return -(QUIESCENCE_MATE - (ply as i32) - 1);
    }

    let forced_moves: Vec<Coord> = if opp_fives.len() == 1 {
        let block = opp_fives[0];
        if is_legal_stone(board, profile, to_move, block) {
            vec![block]
        } else {
            return -(QUIESCENCE_MATE - (ply as i32) - 1);
        }
    } else {
        // Otherwise stand pat is allowed, and we only search forcing Fours!
        if stand_pat >= beta {
            return beta;
        }
        if stand_pat > alpha {
            alpha = stand_pat;
        }
        let ta = analyze_threats(board, profile, to_move);
        ta.attacker_threats
            .into_iter()
            .filter(|t| {
                matches!(
                    t.category,
                    ThreatCategory::StraightFour | ThreatCategory::DoubleFour | ThreatCategory::ClosedFour
                )
            })
            .take(4)
            .map(|t| t.gain_square)
            .collect()
    };

    for m in forced_moves {
        if board.place_stone(m, to_move).is_err() {
            continue;
        }
        let mut child_pv = Vec::new();
        let sc = -quiesce_rec(
            board,
            profile,
            opp,
            ply + 1,
            max_ply,
            -beta,
            -alpha,
            nodes,
            max_depth_hit,
            &mut child_pv,
        );
        let _ = board.remove_stone(m);

        if sc >= beta {
            return beta;
        }
        if sc > alpha {
            alpha = sc;
            pv.clear();
            pv.push(m);
            pv.extend(child_pv);
        }
    }

    alpha
}
