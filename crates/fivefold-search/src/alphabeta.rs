use std::collections::HashMap;
use std::time::Instant;

use fivefold_core::{Board, Cell, Color, Coord, RuleProfile, WinRule, ZOBRIST};
use fivefold_eval::{evaluate_classical, extract_board_features, score_move_with_policy, PolicyValueNet};
use fivefold_threat::is_legal_stone;

const MATE_SCORE: i32 = 100_000;
const MAX_KILLER_PLY: usize = 64;

/// Controls whether search uses classical evaluation alone or integrates a learned policy/value net.
#[derive(Debug, Clone)]
pub enum EvalMode<'a> {
    ClassicalOnly,
    LearnedPolicyRanking(&'a PolicyValueNet),
    LearnedBlended {
        net: &'a PolicyValueNet,
        value_weight: f32,
    },
}

/// Resource bounds for alpha-beta PVS search.
#[derive(Debug, Clone, Copy)]
pub struct SearchLimits {
    pub max_depth: usize,
    pub max_nodes: u64,
    pub time_limit_ms: u64,
    pub candidate_cap: usize,
}

impl Default for SearchLimits {
    fn default() -> Self {
        Self {
            max_depth: 6,
            max_nodes: 80_000,
            time_limit_ms: 800,
            candidate_cap: 20,
        }
    }
}

/// Candidate move scoring telemetry returned from root search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootCandidateAdvice {
    pub coord: Coord,
    pub score_cp: i32,
}

/// Output of limit-aware iterative-deepening alpha-beta search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlphaBetaResult {
    pub best_move: Option<Coord>,
    pub score_cp: i32,
    pub completed_depth: usize,
    pub nodes_explored: u64,
    pub elapsed_ms: u64,
    pub timed_out: bool,
    pub is_exact_mate: bool,
    pub principal_variation: Vec<Coord>,
    pub top_candidates: Vec<RootCandidateAdvice>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bound {
    Exact,
    Lower,
    Upper,
}

#[derive(Debug, Clone, Copy)]
struct TtSlot {
    depth: usize,
    score: i32,
    bound: Bound,
    best_move: Option<Coord>,
}

// A bounded heap holds the worst retained move first: lower score, then larger coordinate.
struct CandidateRanks {
    cap: usize,
    sparse: bool,
    all: Vec<(i32, Coord)>,
    heap: std::collections::BinaryHeap<(std::cmp::Reverse<i32>, Coord)>,
}

impl CandidateRanks {
    fn new(cap: usize, available: usize) -> Self {
        let sparse = cap.saturating_mul(4) < available;
        Self {
            cap,
            sparse,
            all: Vec::with_capacity(if sparse { 0 } else { available }),
            heap: std::collections::BinaryHeap::with_capacity(if sparse { cap } else { 0 }),
        }
    }

    fn push(&mut self, score: i32, coord: Coord) {
        if self.cap == 0 {
            return;
        }
        if !self.sparse {
            self.all.push((score, coord));
            return;
        }
        let item = (std::cmp::Reverse(score), coord);
        if self.heap.len() < self.cap {
            self.heap.push(item);
        } else if self.heap.peek().is_some_and(|worst| item < *worst) {
            *self.heap.peek_mut().expect("nonempty bounded heap") = item;
        }
    }

    fn finish(mut self) -> Vec<Coord> {
        if self.sparse {
            self.all = self.heap.into_iter().map(|(score, coord)| (score.0, coord)).collect();
        }
        self.all.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        self.all.into_iter().take(self.cap).map(|(_, coord)| coord).collect()
    }
}

struct AlphaBetaCtx<'a> {
    board: &'a mut Board,
    profile: &'a RuleProfile,
    eval_mode: EvalMode<'a>,
    limits: SearchLimits,
    start: Instant,
    nodes: u64,
    aborted: bool,
    tt: HashMap<(u64, u64, Color), TtSlot>,
    killers: [[Option<Coord>; 2]; MAX_KILLER_PLY],
    history: [[i32; 361]; 2],
}

impl<'a> AlphaBetaCtx<'a> {
    #[inline]
    fn check_limits(&mut self) -> bool {
        if self.aborted {
            return false;
        }
        if self.nodes >= self.limits.max_nodes {
            self.aborted = true;
            return false;
        }
        if self.nodes % 256 == 0
            && self.start.elapsed().as_millis() as u64 >= self.limits.time_limit_ms
        {
            self.aborted = true;
            return false;
        }
        true
    }

    fn evaluate_leaf(&mut self, to_move: Color) -> i32 {
        let classical = evaluate_classical(self.board, self.profile, to_move).total_cp;
        match &self.eval_mode {
            EvalMode::ClassicalOnly | EvalMode::LearnedPolicyRanking(_) => classical,
            EvalMode::LearnedBlended { net, value_weight } => {
                let feats = extract_board_features(self.board, self.profile, to_move);
                let nn_cp = (net.forward_value(&feats) * 8_000.0) as i32;
                let w = value_weight.clamp(0.0, 0.5);
                ((classical as f32) * (1.0 - w) + (nn_cp as f32) * w) as i32
            }
        }
    }

    fn generate_layered_candidates(&mut self, to_move: Color, ply: usize, tt_move: Option<Coord>) -> Vec<Coord> {
        let n = self.board.size();
        let opp = to_move.opponent();
        let own_rule = self.profile.win_rule_for(to_move);
        let opp_rule = self.profile.win_rule_for(opp);

        let raw: Vec<Coord> = if self.board.stone_count() == 0 {
            let mid = n / 2;
            vec![Coord::new(mid, mid)]
        } else {
            let masks = self.board.compute_move_masks();
            if masks.neighborhood_r2.is_empty() {
                let mut all = Vec::new();
                for r in 0..n {
                    for c in 0..n {
                        let coord = Coord::new(r, c);
                        if self.board.get(coord) == Cell::Empty {
                            all.push(coord);
                        }
                    }
                }
                all
            } else {
                masks.neighborhood_r2
            }
        };

        let k0 = if ply < MAX_KILLER_PLY { self.killers[ply][0] } else { None };
        let k1 = if ply < MAX_KILLER_PLY { self.killers[ply][1] } else { None };
        let policy_net = match &self.eval_mode {
            EvalMode::ClassicalOnly => None,
            EvalMode::LearnedPolicyRanking(net) => Some(*net),
            EvalMode::LearnedBlended { net, .. } => Some(*net),
        };

        let mut immediate_wins = Vec::new();
        let mut forced_blocks = Vec::new();
        let mut scored = CandidateRanks::new(self.limits.candidate_cap, raw.len());

        for c in raw {
            if !is_legal_stone(self.board, self.profile, to_move, c) {
                continue;
            }
            let own = self.board.cell_summary(c, to_move).clone();
            let def = self.board.cell_summary(c, opp).clone();

            let own_wins = own.fives > 0 || (own_rule == WinRule::FiveOrMore && own.overlines > 0);
            if own_wins {
                immediate_wins.push(c);
                continue;
            }
            let opp_wins = (def.fives > 0 || (opp_rule == WinRule::FiveOrMore && def.overlines > 0))
                && is_legal_stone(self.board, self.profile, opp, c);
            if opp_wins {
                forced_blocks.push(c);
            }

            let mut order_score = (own.score as i32) * 3 + (def.score as i32) * 2;
            if Some(c) == tt_move {
                order_score += 500_000;
            } else if opp_wins {
                order_score += 300_000;
            } else if own.open_fours > 0 || own.total_fours >= 2 {
                order_score += 180_000;
            } else if def.open_fours > 0 || def.total_fours >= 2 {
                order_score += 140_000;
            } else if Some(c) == k0 {
                order_score += 40_000;
            } else if Some(c) == k1 {
                order_score += 30_000;
            }
            order_score += self.history[to_move.index()][c.to_index(n)] / 16;

            if let Some(net) = policy_net {
                let logit = score_move_with_policy(net, self.board, self.profile, to_move, c);
                order_score += (logit * 250.0) as i32;
            }
            scored.push(order_score, c);
        }

        if !immediate_wins.is_empty() {
            return immediate_wins;
        }
        if !forced_blocks.is_empty() {
            // If opponent has 1+ winning fives, only blocking squares (or counter-wins already returned) matter.
            return forced_blocks;
        }

        scored.finish()
    }

    fn pvs(
        &mut self,
        to_move: Color,
        last_move: Option<(Coord, Color)>,
        depth: usize,
        ply: usize,
        mut alpha: i32,
        beta: i32,
    ) -> i32 {
        if !self.check_limits() {
            return 0;
        }
        self.nodes += 1;

        if let Some((lm, lc)) = last_move {
            if self.board.is_winning_move(lm, lc) {
                let mate_val = MATE_SCORE - (ply as i32);
                return if lc == to_move { mate_val } else { -mate_val };
            }
        }
        if self.board.is_full() {
            return 0;
        }
        if depth == 0 {
            return self.evaluate_leaf(to_move);
        }

        let z = ZOBRIST.hash_board(self.board, Some(to_move), self.profile.id);
        let mut tt_move = None;
        if let Some(slot) = self.tt.get(&(z.hi, z.lo, to_move)).copied() {
            tt_move = slot.best_move;
            if slot.depth >= depth {
                match slot.bound {
                    Bound::Exact => return slot.score,
                    Bound::Lower if slot.score >= beta => return slot.score,
                    Bound::Upper if slot.score <= alpha => return slot.score,
                    _ => {}
                }
            }
        }

        let candidates = self.generate_layered_candidates(to_move, ply, tt_move);
        if candidates.is_empty() {
            // No legal moves (Renju foul box-in or full): loss.
            return -(MATE_SCORE - (ply as i32));
        }

        let orig_alpha = alpha;
        let mut best_score = i32::MIN + 1;
        let mut best_move = candidates[0];
        let n = self.board.size();

        for (idx, &m) in candidates.iter().enumerate() {
            if self.board.place_stone(m, to_move).is_err() {
                continue;
            }
            let score = if idx == 0 {
                -self.pvs(
                    to_move.opponent(),
                    Some((m, to_move)),
                    depth - 1,
                    ply + 1,
                    -beta,
                    -alpha,
                )
            } else {
                let mut s = -self.pvs(
                    to_move.opponent(),
                    Some((m, to_move)),
                    depth - 1,
                    ply + 1,
                    -alpha - 1,
                    -alpha,
                );
                if !self.aborted && s > alpha && s < beta {
                    s = -self.pvs(
                        to_move.opponent(),
                        Some((m, to_move)),
                        depth - 1,
                        ply + 1,
                        -beta,
                        -alpha,
                    );
                }
                s
            };
            let _ = self.board.remove_stone(m);

            if self.aborted {
                return 0;
            }

            if score > best_score {
                best_score = score;
                best_move = m;
            }
            if score > alpha {
                alpha = score;
            }
            if alpha >= beta {
                if ply < MAX_KILLER_PLY && self.killers[ply][0] != Some(m) {
                    self.killers[ply][1] = self.killers[ply][0];
                    self.killers[ply][0] = Some(m);
                }
                let h_slot = &mut self.history[to_move.index()][m.to_index(n)];
                *h_slot = (*h_slot + (depth as i32) * (depth as i32) * 8).min(200_000);
                break;
            }
        }

        let bound = if best_score <= orig_alpha {
            Bound::Upper
        } else if best_score >= beta {
            Bound::Lower
        } else {
            Bound::Exact
        };
        self.tt.insert(
            (z.hi, z.lo, to_move),
            TtSlot {
                depth,
                score: best_score,
                bound,
                best_move: Some(best_move),
            },
        );
        best_score
    }

    fn extract_pv(&mut self, to_move: Color, max_len: usize) -> Vec<Coord> {
        let mut pv = Vec::new();
        let mut played = Vec::new();
        let mut cur_color = to_move;
        for _ in 0..max_len {
            let z = ZOBRIST.hash_board(self.board, Some(cur_color), self.profile.id);
            let Some(slot) = self.tt.get(&(z.hi, z.lo, cur_color)) else {
                break;
            };
            let Some(m) = slot.best_move else {
                break;
            };
            if self.board.place_stone(m, cur_color).is_err() {
                break;
            }
            pv.push(m);
            played.push(m);
            if self.board.is_winning_move(m, cur_color) {
                break;
            }
            cur_color = cur_color.opponent();
        }
        for m in played.into_iter().rev() {
            let _ = self.board.remove_stone(m);
        }
        pv
    }
}

/// Runs iterative-deepening PVS alpha-beta search on `board` for `to_move`.
pub fn search_alpha_beta(
    board: &mut Board,
    profile: &RuleProfile,
    to_move: Color,
    eval_mode: EvalMode<'_>,
    limits: SearchLimits,
) -> AlphaBetaResult {
    let start = Instant::now();
    let mut ctx = AlphaBetaCtx {
        board,
        profile,
        eval_mode,
        limits,
        start,
        nodes: 0,
        aborted: false,
        tt: HashMap::new(),
        killers: [[None; 2]; MAX_KILLER_PLY],
        history: [[0; 361]; 2],
    };

    let root_cands = ctx.generate_layered_candidates(to_move, 0, None);
    if root_cands.is_empty() {
        return AlphaBetaResult {
            best_move: None,
            score_cp: -MATE_SCORE,
            completed_depth: 0,
            nodes_explored: 0,
            elapsed_ms: 0,
            timed_out: false,
            is_exact_mate: true,
            principal_variation: Vec::new(),
            top_candidates: Vec::new(),
        };
    }

    let mut best_move = Some(root_cands[0]);
    let mut best_score = 0i32;
    let mut completed_depth = 0usize;
    let mut top_candidates = Vec::new();

    for depth in 1..=limits.max_depth.max(1) {
        let mut depth_scores: Vec<RootCandidateAdvice> = Vec::with_capacity(root_cands.len());
        let mut alpha = -MATE_SCORE - 100;
        let beta = MATE_SCORE + 100;
        let mut depth_best_move = root_cands[0];
        let mut depth_best_score = i32::MIN + 1;

        // Reorder root candidates placing previous iteration's best first.
        let mut ordered = root_cands.clone();
        if let Some(prev) = best_move {
            if let Some(pos) = ordered.iter().position(|&c| c == prev) {
                ordered.swap(0, pos);
            }
        }

        for (i, &m) in ordered.iter().enumerate() {
            if ctx.board.place_stone(m, to_move).is_err() {
                continue;
            }
            let sc = if i == 0 {
                -ctx.pvs(
                    to_move.opponent(),
                    Some((m, to_move)),
                    depth - 1,
                    1,
                    -beta,
                    -alpha,
                )
            } else {
                let mut s = -ctx.pvs(
                    to_move.opponent(),
                    Some((m, to_move)),
                    depth - 1,
                    1,
                    -alpha - 1,
                    -alpha,
                );
                if !ctx.aborted && s > alpha && s < beta {
                    s = -ctx.pvs(
                        to_move.opponent(),
                        Some((m, to_move)),
                        depth - 1,
                        1,
                        -beta,
                        -alpha,
                    );
                }
                s
            };
            let _ = ctx.board.remove_stone(m);

            if ctx.aborted {
                break;
            }
            depth_scores.push(RootCandidateAdvice {
                coord: m,
                score_cp: sc,
            });
            if sc > depth_best_score {
                depth_best_score = sc;
                depth_best_move = m;
            }
            if sc > alpha {
                alpha = sc;
            }
        }

        if ctx.aborted {
            break;
        }

        completed_depth = depth;
        best_move = Some(depth_best_move);
        best_score = depth_best_score;
        depth_scores.sort_by(|a, b| b.score_cp.cmp(&a.score_cp));
        depth_scores.truncate(5);
        top_candidates = depth_scores;

        let z = ZOBRIST.hash_board(ctx.board, Some(to_move), ctx.profile.id);
        ctx.tt.insert(
            (z.hi, z.lo, to_move),
            TtSlot {
                depth,
                score: best_score,
                bound: Bound::Exact,
                best_move,
            },
        );

        if best_score.abs() >= MATE_SCORE - 200 {
            break;
        }
    }

    let pv = ctx.extract_pv(to_move, completed_depth.max(1));
    AlphaBetaResult {
        best_move,
        score_cp: best_score,
        completed_depth,
        nodes_explored: ctx.nodes,
        elapsed_ms: start.elapsed().as_millis() as u64,
        timed_out: ctx.aborted,
        is_exact_mate: best_score.abs() >= MATE_SCORE - 200,
        principal_variation: pv,
        top_candidates,
    }
}

#[cfg(test)]
mod rank_selection_tests {
    use super::*;
    use std::io::Write;

    fn literal(input: &[(i32, Coord)], cap: usize) -> Vec<Coord> {
        let mut scored = input.to_vec();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        scored.into_iter().take(cap).map(|(_, c)| c).collect()
    }

    fn bounded(input: &[(i32, Coord)], cap: usize) -> Vec<Coord> {
        let mut ranks = CandidateRanks::new(cap, input.len());
        for &(score, coord) in input {
            ranks.push(score, coord);
            if ranks.sparse {
                assert!(ranks.heap.len() <= cap);
                assert!(ranks.all.is_empty());
            }
        }
        ranks.finish()
    }

    fn cohort(seed: u32) -> Vec<(i32, Coord)> {
        let mut x = seed;
        (0..361usize).map(|i| {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            ((x % 97) as i32 - 48, Coord::new((i / 19) as u8, (i % 19) as u8))
        }).collect()
    }

    #[test]
    fn bounded_ranking_matches_exact_legacy_order() {
        let mut count = 0;
        for seed in 0..64 {
            let input = cohort(seed);
            for n in [0, 1, 13, 64, 180, 361] {
                for cap in [0, 1, 3, 20, 90, 180, 361, 500] {
                    let rows = &input[..n];
                    assert_eq!(bounded(rows, cap), literal(rows, cap));
                    count += 1;
                }
            }
        }
        writeln!(std::io::stdout().lock(), "bounded PVS exact ranking cases: {count}").unwrap();
    }

    #[test]
    fn bounded_ranking_paired_medians() {
        let input = cohort(7101);
        for cap in [20, 180] {
            let expected = literal(&input, cap);
            let old = || literal(std::hint::black_box(&input), cap);
            // Measure production selection without per-row diagnostic assertions.
            let new = || {
                let mut ranks = CandidateRanks::new(cap, input.len());
                for &(score, coord) in std::hint::black_box(&input) {
                    ranks.push(score, coord);
                }
                ranks.finish()
            };
            assert_eq!(old(), new());
            let measure = |f: &dyn Fn() -> Vec<Coord>| {
                let start = Instant::now();
                let mut actual = Vec::new();
                for _ in 0..128 {
                    actual = std::hint::black_box(f());
                }
                let micros = start.elapsed().as_micros();
                assert_eq!(actual, expected);
                micros
            };
            let _ = measure(&old);
            let _ = measure(&new);
            let mut before = Vec::new();
            let mut after = Vec::new();
            for pass in 0..6 {
                if pass % 2 == 0 {
                    before.push(measure(&old));
                    after.push(measure(&new));
                } else {
                    after.push(measure(&new));
                    before.push(measure(&old));
                }
            }
            before.sort_unstable();
            after.sort_unstable();
            writeln!(std::io::stdout().lock(),
                "PVS ranking n=361 cap={cap}: paired median {} -> {} us (128 selections)",
                before[3], after[3]).unwrap();
        }
    }
}
