use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Color, Coord, RuleProfile};

use crate::alphabeta::{search_alpha_beta, AlphaBetaResult, EvalMode, SearchLimits};

/// Configuration for dynamic time allocation across game phases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeManagerConfig {
    pub base_ms: u64,
    pub increment_ms: u64,
    pub panic_multiplier_pct: u64,
    pub max_depth_cap: usize,
    pub max_nodes_per_iter: u64,
}

impl Default for TimeManagerConfig {
    fn default() -> Self {
        Self {
            base_ms: 400,
            increment_ms: 40,
            panic_multiplier_pct: 145,
            max_depth_cap: 8,
            max_nodes_per_iter: 80_000,
        }
    }
}

/// Telemetry from a single iterative-deepening slice inside the search controller.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IterationTelemetry {
    pub target_depth: usize,
    pub completed_depth: usize,
    pub best_move: Option<Coord>,
    pub score_cp: i32,
    pub nodes_explored: u64,
    pub elapsed_ms: u64,
    pub pv_changed: bool,
    pub panic_extended: bool,
}

/// Full telemetry and chosen move returned by `run_controlled_search`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlledSearchReport {
    pub best_move: Option<Coord>,
    pub score_cp: i32,
    pub final_depth: usize,
    pub total_nodes: u64,
    pub total_elapsed_ms: u64,
    pub nps: u64,
    pub pv_stable_count: usize,
    pub iterations: Vec<IterationTelemetry>,
    pub principal_variation: Vec<Coord>,
}

/// Computes adaptive `(soft_ms, hard_ms)` budgets based on board fullness and ply urgency.
pub fn compute_phase_budget(
    board: &Board,
    ply_index: usize,
    cfg: TimeManagerConfig,
) -> (u64, u64) {
    let total_cells = usize::from(board.size()) * usize::from(board.size());
    let occupancy_pct = (board.stone_count() * 100) / total_cells.max(1);
    let midgame_boost = if (6..=40).contains(&ply_index) {
        120
    } else if occupancy_pct > 55 {
        75
    } else {
        100
    };
    let soft_ms = ((cfg.base_ms * midgame_boost) / 100 + cfg.increment_ms).max(40);
    let hard_ms = ((soft_ms * cfg.panic_multiplier_pct) / 100).max(soft_ms + 20);
    (soft_ms, hard_ms)
}

/// Executes depth-by-depth controlled search with PV-stability detection, aspiration fail-low
/// panic extension, and node-per-second telemetry.
pub fn run_controlled_search(
    board: &mut Board,
    profile: &RuleProfile,
    to_move: Color,
    eval_mode: EvalMode<'_>,
    ply_index: usize,
    cfg: TimeManagerConfig,
) -> ControlledSearchReport {
    let start = std::time::Instant::now();
    let (soft_ms, hard_ms) = compute_phase_budget(board, ply_index, cfg);
    let mut iterations = Vec::new();
    let mut prev_best: Option<Coord> = None;
    let mut prev_score: i32 = 0;
    let mut pv_stable_count = 0usize;
    let mut total_nodes = 0u64;
    let mut best_res: Option<AlphaBetaResult> = None;
    let mut panic_budget = soft_ms;

    for target_depth in 1..=cfg.max_depth_cap {
        let elapsed_so_far = start.elapsed().as_millis() as u64;
        if target_depth > 1 && elapsed_so_far >= panic_budget {
            break;
        }
        let rem_ms = panic_budget.saturating_sub(elapsed_so_far).max(15);
        let res = search_alpha_beta(
            board,
            profile,
            to_move,
            eval_mode.clone(),
            SearchLimits {
                max_depth: target_depth,
                max_nodes: cfg.max_nodes_per_iter,
                time_limit_ms: rem_ms,
                candidate_cap: 20,
            },
        );
        total_nodes += res.nodes_explored;
        let pv_changed = prev_best != res.best_move && prev_best.is_some();
        if !pv_changed && res.best_move.is_some() {
            pv_stable_count += 1;
        } else {
            pv_stable_count = 0;
        }

        // Trigger time extension within `hard_ms` if PV flipped or score dropped significantly.
        let score_drop = prev_score - res.score_cp >= 120 && target_depth >= 2;
        let mut panic_extended = false;
        if (pv_changed || score_drop) && panic_budget < hard_ms {
            panic_budget = hard_ms;
            panic_extended = true;
        }

        prev_best = res.best_move;
        prev_score = res.score_cp;
        iterations.push(IterationTelemetry {
            target_depth,
            completed_depth: res.completed_depth,
            best_move: res.best_move,
            score_cp: res.score_cp,
            nodes_explored: res.nodes_explored,
            elapsed_ms: res.elapsed_ms,
            pv_changed,
            panic_extended,
        });

        let is_mate = res.is_exact_mate;
        let timed_out = res.timed_out;
        best_res = Some(res);

        if is_mate || timed_out {
            break;
        }
        // Early stop if PV is stable for 3 consecutive plies and half of soft budget is spent.
        if pv_stable_count >= 3 && (start.elapsed().as_millis() as u64) * 2 >= soft_ms {
            break;
        }
    }

    let total_elapsed_ms = start.elapsed().as_millis() as u64;
    let nps = if total_elapsed_ms > 0 {
        (total_nodes.saturating_mul(1_000)) / total_elapsed_ms
    } else {
        total_nodes.saturating_mul(1_000)
    };

    match best_res {
        Some(r) => ControlledSearchReport {
            best_move: r.best_move,
            score_cp: r.score_cp,
            final_depth: r.completed_depth,
            total_nodes,
            total_elapsed_ms,
            nps,
            pv_stable_count,
            iterations,
            principal_variation: r.principal_variation,
        },
        None => ControlledSearchReport {
            best_move: None,
            score_cp: 0,
            final_depth: 0,
            total_nodes,
            total_elapsed_ms,
            nps,
            pv_stable_count,
            iterations,
            principal_variation: Vec::new(),
        },
    }
}
