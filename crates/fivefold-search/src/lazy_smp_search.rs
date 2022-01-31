use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Cell, Color, Coord, RuleProfile};
use fivefold_eval::PolicyValueNet;
use fivefold_threat::is_legal_stone;

use crate::alphabeta::{search_alpha_beta, EvalMode, SearchLimits};

/// Candidate root portfolio evaluation produced in parallel across workers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParallelRootCandidate {
    pub root_move: Coord,
    pub algebraic: String,
    pub score_for_to_move_cp: i32,
    pub nodes_explored: u64,
    pub completed_depth: usize,
    pub pv: Vec<Coord>,
}

/// Result returned by `run_parallel_root_search`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParallelSearchReport {
    pub best_move: Option<Coord>,
    pub best_score_cp: i32,
    pub workers_dispatched: usize,
    pub total_nodes: u64,
    pub elapsed_ms: u64,
    pub ranked_roots: Vec<ParallelRootCandidate>,
}

/// Evaluates top tactical root candidates in parallel with Rayon using independent cloned boards,
/// deterministic sort tie-breaking, and immediate mate/block guards.
pub fn run_parallel_root_search(
    board: &mut Board,
    profile: &RuleProfile,
    to_move: Color,
    net: Option<&PolicyValueNet>,
    max_roots: usize,
    per_root_limits: SearchLimits,
) -> ParallelSearchReport {
    let start = std::time::Instant::now();
    let n = board.size();
    let opp = to_move.opponent();

    let masks = board.compute_move_masks();
    let mut pool: Vec<Coord> = if board.stone_count() == 0 {
        vec![Coord::new(n / 2, n / 2)]
    } else if masks.neighborhood_r2.is_empty() {
        let mut all = Vec::new();
        for r in 0..n {
            for c in 0..n {
                let coord = Coord::new(r, c);
                if board.get(coord) == Cell::Empty {
                    all.push(coord);
                }
            }
        }
        all
    } else {
        masks.neighborhood_r2
    };

    pool.retain(|&c| board.get(c) == Cell::Empty && is_legal_stone(board, profile, to_move, c));

    // Check immediate winning 5 first.
    for &mv in &pool {
        if board.place_stone(mv, to_move).is_ok() {
            let won = board.is_winning_move(mv, to_move);
            let _ = board.remove_stone(mv);
            if won {
                return ParallelSearchReport {
                    best_move: Some(mv),
                    best_score_cp: 100_000,
                    workers_dispatched: 1,
                    total_nodes: 1,
                    elapsed_ms: start.elapsed().as_millis() as u64,
                    ranked_roots: vec![ParallelRootCandidate {
                        root_move: mv,
                        algebraic: mv.to_algebraic(n),
                        score_for_to_move_cp: 100_000,
                        nodes_explored: 1,
                        completed_depth: 1,
                        pv: vec![mv],
                    }],
                };
            }
        }
    }

    let mut scored_roots: Vec<(Coord, i32)> = pool
        .into_iter()
        .map(|c| {
            let s_own = board.cell_summary(c, to_move).score.min(100_000) as i32;
            let s_opp = board.cell_summary(c, opp).score.min(100_000) as i32;
            (c, s_own * 3 + s_opp * 2)
        })
        .collect();
    scored_roots.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    if max_roots > 0 && scored_roots.len() > max_roots {
        scored_roots.truncate(max_roots);
    }

    let base_board = board.clone();
    let workers_dispatched = scored_roots.len();

    let mut ranked_roots: Vec<ParallelRootCandidate> = scored_roots
        .into_par_iter()
        .filter_map(|(root_move, _)| {
            let mut b = base_board.clone();
            b.place_stone(root_move, to_move).ok()?;
            let eval_mode = match net {
                Some(m) => EvalMode::LearnedBlended {
                    net: m,
                    value_weight: 0.25,
                },
                None => EvalMode::ClassicalOnly,
            };
            let res = search_alpha_beta(&mut b, profile, opp, eval_mode, per_root_limits);
            let mut pv = vec![root_move];
            pv.extend(res.principal_variation);
            Some(ParallelRootCandidate {
                root_move,
                algebraic: root_move.to_algebraic(n),
                score_for_to_move_cp: -res.score_cp,
                nodes_explored: res.nodes_explored,
                completed_depth: res.completed_depth + 1,
                pv,
            })
        })
        .collect();

    ranked_roots.sort_by(|a, b| {
        b.score_for_to_move_cp
            .cmp(&a.score_for_to_move_cp)
            .then_with(|| a.root_move.cmp(&b.root_move))
    });

    let total_nodes: u64 = ranked_roots.iter().map(|r| r.nodes_explored).sum();
    let best_move = ranked_roots.first().map(|r| r.root_move);
    let best_score_cp = ranked_roots.first().map_or(0, |r| r.score_for_to_move_cp);

    ParallelSearchReport {
        best_move,
        best_score_cp,
        workers_dispatched,
        total_nodes,
        elapsed_ms: start.elapsed().as_millis() as u64,
        ranked_roots,
    }
}
