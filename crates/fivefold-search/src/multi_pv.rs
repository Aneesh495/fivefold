use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Cell, Color, Coord, RuleProfile};
use fivefold_threat::is_legal_stone;

use crate::alphabeta::{search_alpha_beta, EvalMode, SearchLimits};

/// Independent principal-variation line for one root candidate move.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiPvLine {
    pub rank: usize,
    pub root_move: Coord,
    pub algebraic: String,
    pub score_cp: i32,
    pub depth: usize,
    pub nodes_explored: u64,
    pub continuation_algebraic: Vec<String>,
    pub continuation_coords: Vec<Coord>,
}

/// Computes independent Multi-PV search lines for the top `num_lines` tactical candidates
/// on `board` for `to_move`.
pub fn search_multi_pv(
    board: &mut Board,
    profile: &RuleProfile,
    to_move: Color,
    eval_mode: EvalMode<'_>,
    limits: SearchLimits,
    num_lines: usize,
) -> Vec<MultiPvLine> {
    let n = board.size();
    let masks = board.compute_move_masks();
    let mut raw: Vec<Coord> = if board.stone_count() == 0 {
        vec![Coord::new(n / 2, n / 2)]
    } else if masks.neighborhood_r2.is_empty() {
        let mut out = Vec::new();
        for r in 0..n {
            for c in 0..n {
                let coord = Coord::new(r, c);
                if board.get(coord) == Cell::Empty {
                    out.push(coord);
                }
            }
        }
        out
    } else {
        masks.neighborhood_r2
    };

    raw.retain(|&c| is_legal_stone(board, profile, to_move, c));
    raw.sort_by(|&a, &b| {
        let sa = (board.cell_summary(a, to_move).score as i32) * 3
            + (board.cell_summary(a, to_move.opponent()).score as i32) * 2;
        let sb = (board.cell_summary(b, to_move).score as i32) * 3
            + (board.cell_summary(b, to_move.opponent()).score as i32) * 2;
        sb.cmp(&sa).then_with(|| a.cmp(&b))
    });
    raw.truncate(num_lines.clamp(1, 6));

    let per_line_limits = SearchLimits {
        max_depth: limits.max_depth.saturating_sub(1).max(1),
        max_nodes: (limits.max_nodes / (raw.len().max(1) as u64)).max(400),
        time_limit_ms: (limits.time_limit_ms / (raw.len().max(1) as u64)).max(40),
        candidate_cap: limits.candidate_cap,
    };

    let mut lines = Vec::with_capacity(raw.len());
    for m in raw {
        if board.place_stone(m, to_move).is_err() {
            continue;
        }
        if board.is_winning_move(m, to_move) {
            let _ = board.remove_stone(m);
            lines.push(MultiPvLine {
                rank: 0,
                root_move: m,
                algebraic: m.to_algebraic(n),
                score_cp: 99_500,
                depth: 1,
                nodes_explored: 1,
                continuation_algebraic: vec![m.to_algebraic(n)],
                continuation_coords: vec![m],
            });
            continue;
        }

        let res = search_alpha_beta(
            board,
            profile,
            to_move.opponent(),
            eval_mode.clone(),
            per_line_limits,
        );
        let _ = board.remove_stone(m);

        let mut coords = vec![m];
        coords.extend(res.principal_variation);
        let algs: Vec<String> = coords.iter().map(|c| c.to_algebraic(n)).collect();

        lines.push(MultiPvLine {
            rank: 0,
            root_move: m,
            algebraic: m.to_algebraic(n),
            score_cp: -res.score_cp,
            depth: res.completed_depth + 1,
            nodes_explored: res.nodes_explored,
            continuation_algebraic: algs,
            continuation_coords: coords,
        });
    }

    lines.sort_by(|a, b| b.score_cp.cmp(&a.score_cp));
    for (idx, line) in lines.iter_mut().enumerate() {
        line.rank = idx + 1;
    }
    lines
}
