use std::collections::HashSet;
use serde::{Deserialize, Serialize};

use crate::board::Board;
use crate::coord::{Cell, Color, Coord, Symmetry};
use crate::opening::GameState;
use crate::opening_validator::canonical_stones_signature;
use crate::patterns::LinePattern;
use crate::profile::RuleProfile;
use crate::renju::evaluate_black_move_renju;

/// Filtering mode used when enumerating legal candidate moves on `Board`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CandidateGenPolicy {
    FullEmptyBoard,
    RadiusOne,
    RadiusTwo,
    RadiusTwoD4Canonical,
}

/// Ranked legal move candidate returned by `generate_legal_candidates`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedCandidate {
    pub coord: Coord,
    pub algebraic: String,
    pub own_tactical_score: u32,
    pub opp_tactical_score: u32,
    pub is_immediate_win: bool,
    pub is_opp_immediate_win: bool,
    pub forms_four_or_three: bool,
    pub priority: i32,
}

/// Complete legal candidate set plus urgency flags for tactical pruning / search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateGenerationOutput {
    pub color: Color,
    pub must_play_win_moves: Vec<Coord>,
    pub must_block_win_moves: Vec<Coord>,
    pub candidates: Vec<GeneratedCandidate>,
    pub total_legal_empty: usize,
}

/// Generates strictly rule-legal candidate moves for `color` on `board` under `profile`,
/// including RIF Renju recursive foul filtering for Black and immediate win/block sorting.
pub fn generate_legal_candidates(
    board: &mut Board,
    profile: &RuleProfile,
    color: Color,
    policy: CandidateGenPolicy,
    limit: usize,
) -> CandidateGenerationOutput {
    let n = board.size();
    let opp = color.opponent();
    let check_renju_black = color == Color::Black && profile.has_forbidden_moves(Color::Black);
    let own_rule = profile.win_rule_for(color);
    let opp_rule = profile.win_rule_for(opp);

    if board.stone_count() == 0 {
        let center = Coord::new(n / 2, n / 2);
        return CandidateGenerationOutput {
            color,
            must_play_win_moves: Vec::new(),
            must_block_win_moves: Vec::new(),
            candidates: vec![GeneratedCandidate {
                coord: center,
                algebraic: center.to_algebraic(n),
                own_tactical_score: 0,
                opp_tactical_score: 0,
                is_immediate_win: false,
                is_opp_immediate_win: false,
                forms_four_or_three: false,
                priority: 100,
            }],
            total_legal_empty: (usize::from(n)) * (usize::from(n)),
        };
    }

    let raw_pool = collect_raw_pool(board, policy);
    let total_legal_empty = raw_pool.len();
    let mut must_play_win = Vec::new();
    let mut must_block_win = Vec::new();
    let mut out = Vec::with_capacity(raw_pool.len());

    for coord in raw_pool {
        if board.get(coord) != Cell::Empty {
            continue;
        }
        if check_renju_black && !evaluate_black_move_renju(board, coord).is_legal {
            continue;
        }
        let own_s = board.cell_summary(coord, color).clone();
        let opp_s = board.cell_summary(coord, opp).clone();

        let is_immediate_win = own_s.fives > 0
            || (own_rule == crate::profile::WinRule::FiveOrMore && own_s.overlines > 0);
        let is_opp_immediate_win = opp_s.fives > 0
            || (opp_rule == crate::profile::WinRule::FiveOrMore && opp_s.overlines > 0);

        if is_immediate_win {
            must_play_win.push(coord);
        }
        if is_opp_immediate_win {
            must_block_win.push(coord);
        }

        let forms_four_or_three = own_s.open_fours > 0
            || own_s.closed_fours > 0
            || own_s.open_threes > 0
            || opp_s.open_fours > 0
            || opp_s.closed_fours > 0;

        let mut prio = (own_s.score.min(120_000) as i32) * 3 + (opp_s.score.min(120_000) as i32) * 2;
        if is_immediate_win {
            prio += 10_000_000;
        } else if is_opp_immediate_win {
            prio += 2_000_000;
        }
        // Small center gravity tie-breaker.
        let center = Coord::new(n / 2, n / 2);
        prio += 16 - i32::from(coord.chebyshev_dist(center));

        out.push(GeneratedCandidate {
            coord,
            algebraic: coord.to_algebraic(n),
            own_tactical_score: own_s.score,
            opp_tactical_score: opp_s.score,
            is_immediate_win,
            is_opp_immediate_win,
            forms_four_or_three,
            priority: prio,
        });
    }

    if policy == CandidateGenPolicy::RadiusTwoD4Canonical && !out.is_empty() {
        out = deduplicate_candidates_d4(board, color, out);
    }

    out.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.coord.cmp(&b.coord)));
    if limit > 0 && out.len() > limit {
        out.truncate(limit);
    }

    CandidateGenerationOutput {
        color,
        must_play_win_moves: must_play_win,
        must_block_win_moves: must_block_win,
        candidates: out,
        total_legal_empty,
    }
}

fn collect_raw_pool(board: &Board, policy: CandidateGenPolicy) -> Vec<Coord> {
    let n = board.size();
    match policy {
        CandidateGenPolicy::FullEmptyBoard => {
            let mut v = Vec::new();
            for r in 0..n {
                for c in 0..n {
                    let coord = Coord::new(r, c);
                    if board.get(coord) == Cell::Empty {
                        v.push(coord);
                    }
                }
            }
            v
        }
        CandidateGenPolicy::RadiusOne => {
            let masks = board.compute_move_masks();
            if masks.neighborhood_r1.is_empty() {
                collect_raw_pool(board, CandidateGenPolicy::FullEmptyBoard)
            } else {
                masks.neighborhood_r1
            }
        }
        CandidateGenPolicy::RadiusTwo | CandidateGenPolicy::RadiusTwoD4Canonical => {
            let masks = board.compute_move_masks();
            if masks.neighborhood_r2.is_empty() {
                collect_raw_pool(board, CandidateGenPolicy::FullEmptyBoard)
            } else {
                masks.neighborhood_r2
            }
        }
    }
}

fn deduplicate_candidates_d4(
    board: &Board,
    next_color: Color,
    candidates: Vec<GeneratedCandidate>,
) -> Vec<GeneratedCandidate> {
    let n = board.size();
    let mut base_stones = Vec::with_capacity(board.stone_count());
    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if let Cell::Stone(col) = board.get(coord) {
                base_stones.push((coord, col));
            }
        }
    }
    let mut seen_sigs = HashSet::new();
    let mut kept = Vec::with_capacity(candidates.len());
    for cand in candidates {
        let mut with_move = base_stones.clone();
        with_move.push((cand.coord, next_color));
        let sig = canonical_stones_signature(&with_move, n);
        if seen_sigs.insert(sig) {
            kept.push(cand);
        }
    }
    let _ = (LinePattern::None, Symmetry::Identity);
    kept
}

/// Validates whether a proposed coordinate is legal in the current `GameState` phase.
pub fn is_action_legal_in_state(state: &mut GameState, coord: Coord) -> bool {
    let mut trial = state.clone();
    trial
        .apply_action(crate::opening::Action::PlaceStone { coord })
        .is_ok()
}
