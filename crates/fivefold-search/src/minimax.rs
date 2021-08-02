use std::collections::HashMap;
use std::time::Instant;

use fivefold_core::{Board, Cell, Color, Coord, RuleProfile, WinRule, ZOBRIST};
use fivefold_threat::is_legal_stone;

/// Exact value returned by bounded full-width minimax (`+1` win for root `to_move`,
/// `0` draw/unknown at depth cutoff, `-1` loss).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MinimaxOutcome {
    Win,
    DrawOrCutoff,
    Loss,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinimaxResult {
    pub outcome: MinimaxOutcome,
    pub best_move: Option<Coord>,
    pub nodes_explored: u64,
    pub reached_exact_terminals: bool,
}

/// Completely separate pure minimax solver (independent of df-pn and alpha-beta) used for
/// exhaustive small-board oracle cross-checks and tactical endgame verification.
pub fn solve_minimax_exact(
    board: &mut Board,
    profile: &RuleProfile,
    to_move: Color,
    max_depth: usize,
    max_nodes: u64,
) -> MinimaxResult {
    let mut nodes = 0u64;
    let mut reached_cutoff = false;
    let mut memo: HashMap<(u64, u64, Color, usize), (i8, Option<Coord>)> = HashMap::new();
    let start = Instant::now();

    let (score, best) = minimax_rec(
        board,
        profile,
        to_move,
        None,
        max_depth,
        max_nodes,
        &mut nodes,
        &mut reached_cutoff,
        &mut memo,
        &start,
    );

    let outcome = if score > 0 {
        MinimaxOutcome::Win
    } else if score < 0 {
        MinimaxOutcome::Loss
    } else {
        MinimaxOutcome::DrawOrCutoff
    };

    MinimaxResult {
        outcome,
        best_move: best,
        nodes_explored: nodes,
        reached_exact_terminals: !reached_cutoff,
    }
}

fn minimax_rec(
    board: &mut Board,
    profile: &RuleProfile,
    to_move: Color,
    last_move: Option<(Coord, Color)>,
    rem_depth: usize,
    max_nodes: u64,
    nodes: &mut u64,
    reached_cutoff: &mut bool,
    memo: &mut HashMap<(u64, u64, Color, usize), (i8, Option<Coord>)>,
    start: &Instant,
) -> (i8, Option<Coord>) {
    *nodes += 1;
    if *nodes >= max_nodes || (*nodes % 1024 == 0 && start.elapsed().as_millis() > 4_000) {
        *reached_cutoff = true;
        return (0, None);
    }

    if let Some((lm, lc)) = last_move {
        if board.is_winning_move(lm, lc) {
            return if lc == to_move { (1, None) } else { (-1, None) };
        }
    }
    if board.is_full() {
        return (0, None);
    }
    if rem_depth == 0 {
        *reached_cutoff = true;
        return (0, None);
    }

    let z = ZOBRIST.hash_board(board, Some(to_move), profile.id);
    if let Some(&cached) = memo.get(&(z.hi, z.lo, to_move, rem_depth)) {
        return cached;
    }

    let n = board.size();
    let win_rule = profile.win_rule_for(to_move);
    let mut legal = Vec::new();
    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if board.get(coord) == Cell::Empty && is_legal_stone(board, profile, to_move, coord) {
                let sum = board.cell_summary(coord, to_move);
                if sum.fives > 0 || (win_rule == WinRule::FiveOrMore && sum.overlines > 0) {
                    memo.insert((z.hi, z.lo, to_move, rem_depth), (1, Some(coord)));
                    return (1, Some(coord));
                }
                legal.push(coord);
            }
        }
    }

    if legal.is_empty() {
        return (-1, None);
    }

    // Order by tactical summary so winning lines are explored first.
    legal.sort_by(|&a, &b| {
        let sa = board.cell_summary(a, to_move).score + board.cell_summary(a, to_move.opponent()).score;
        let sb = board.cell_summary(b, to_move).score + board.cell_summary(b, to_move.opponent()).score;
        sb.cmp(&sa)
    });

    let mut best_val = -2i8;
    let mut best_move = Some(legal[0]);

    for m in legal {
        if board.place_stone(m, to_move).is_err() {
            continue;
        }
        let (child_val, _) = minimax_rec(
            board,
            profile,
            to_move.opponent(),
            Some((m, to_move)),
            rem_depth - 1,
            max_nodes,
            nodes,
            reached_cutoff,
            memo,
            start,
        );
        let _ = board.remove_stone(m);

        let val = -child_val;
        if val > best_val {
            best_val = val;
            best_move = Some(m);
            if best_val == 1 {
                break;
            }
        }
    }

    memo.insert((z.hi, z.lo, to_move, rem_depth), (best_val, best_move));
    (best_val, best_move)
}
