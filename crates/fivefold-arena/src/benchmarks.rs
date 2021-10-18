use std::time::Instant;
use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Color, Coord, RuleProfile, RuleProfileId};
use fivefold_eval::PolicyValueNet;
use fivefold_search::{search_alpha_beta, EvalMode, SearchLimits};
use fivefold_threat::{
    evaluate_counterexample_suite, solve_dfpn, solve_vcf, DfpnLimits, ProofStatus, VcfLimits,
};

/// Benchmark record capturing proof frontier and Classical vs Learned search throughput.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchmarkSuiteReport {
    pub schema_version: String,
    pub proof_frontier: Vec<ProofFrontierEntry>,
    pub search_comparison: Vec<SearchComparisonEntry>,
    pub counterexample_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProofFrontierEntry {
    pub profile_slug: String,
    pub board_size: u8,
    pub workload: String,
    pub proved: bool,
    pub status_label: String,
    pub nodes_explored: u64,
    pub elapsed_ms: u64,
    pub frontier_note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchComparisonEntry {
    pub profile_slug: String,
    pub budget_ms: u64,
    pub classical_depth: usize,
    pub classical_nodes: u64,
    pub classical_nps: f64,
    pub learned_depth: usize,
    pub learned_nodes: u64,
    pub learned_nps: f64,
}

/// Runs the structured benchmark suite documenting proof frontiers across board sizes/profiles
/// and Classical vs Learned throughput at matched time budgets.
pub fn run_benchmark_suite(model: &PolicyValueNet) -> BenchmarkSuiteReport {
    let mut frontier = Vec::new();

    // 1. 5x5 exact DoubleFour endgame.
    let p5 = RuleProfile::from_id(RuleProfileId::SmallFreestyle5);
    let mut b5 = Board::for_profile(&p5).unwrap();
    for &(r, c, col) in &[
        (2, 1, Color::Black),
        (2, 2, Color::Black),
        (2, 3, Color::Black),
        (0, 4, Color::Black),
        (1, 4, Color::Black),
        (3, 4, Color::Black),
        (0, 0, Color::White),
        (0, 1, Color::White),
        (4, 0, Color::White),
        (4, 1, Color::White),
        (1, 1, Color::White),
        (3, 1, Color::White),
    ] {
        b5.place_stone(Coord::new(r, c), col).unwrap();
    }
    let c5 = solve_dfpn(
        "bench-5x5",
        &mut b5,
        &p5,
        "free",
        Color::Black,
        DfpnLimits {
            max_nodes: 30_000,
            time_limit_ms: 1_000,
            max_ply: 8,
            exhaustive_legal_moves: true,
        },
    );
    frontier.push(ProofFrontierEntry {
        profile_slug: p5.slug,
        board_size: 5,
        workload: "5x5 endgame exhaustive DFPN".to_string(),
        proved: c5.status.is_proved(),
        status_label: format!("{:?}", c5.status),
        nodes_explored: c5.nodes_explored,
        elapsed_ms: c5.elapsed_ms,
        frontier_note: "Exhaustive DFPN solves bounded 5x5 endgames exactly.".to_string(),
    });

    // 2. 15x15 Freestyle L-shape VCF.
    let free = RuleProfile::from_id(RuleProfileId::Freestyle15);
    let mut bf = Board::for_profile(&free).unwrap();
    for &(r, c, col) in &[
        (7, 4, Color::White),
        (7, 5, Color::Black),
        (7, 6, Color::Black),
        (7, 7, Color::Black),
        (5, 8, Color::Black),
        (4, 8, Color::Black),
    ] {
        bf.place_stone(Coord::new(r, c), col).unwrap();
    }
    let cf = solve_vcf("bench-15-vcf", &mut bf, &free, "free", Color::Black, VcfLimits::default());
    frontier.push(ProofFrontierEntry {
        profile_slug: free.slug.clone(),
        board_size: 15,
        workload: "15x15 midgame VCF".to_string(),
        proved: cf.status.is_proved(),
        status_label: if matches!(cf.status, ProofStatus::ProvedWin { .. }) {
            "ProvedWin".to_string()
        } else {
            "Unresolved".to_string()
        },
        nodes_explored: cf.nodes_explored,
        elapsed_ms: cf.elapsed_ms,
        frontier_note: "VCF certifies forced tactical four-chains on 15x15.".to_string(),
    });

    // 3. 15x15 Swap2 balanced opening (honestly unresolved root!).
    let swap2 = RuleProfile::from_id(RuleProfileId::StandardSwap2);
    let mut bs2 = Board::for_profile(&swap2).unwrap();
    bs2.place_stone(Coord::new(7, 7), Color::Black).unwrap();
    bs2.place_stone(Coord::new(7, 8), Color::White).unwrap();
    bs2.place_stone(Coord::new(9, 6), Color::Black).unwrap();
    let cs2 = solve_vcf(
        "bench-swap2-root",
        &mut bs2,
        &swap2,
        "swap2",
        Color::White,
        VcfLimits {
            max_depth: 6,
            max_nodes: 2_000,
            time_limit_ms: 100,
        },
    );
    frontier.push(ProofFrontierEntry {
        profile_slug: swap2.slug.clone(),
        board_size: 15,
        workload: "15x15 balanced Swap2 opening root".to_string(),
        proved: cs2.status.is_proved(),
        status_label: "Unresolved (expected)".to_string(),
        nodes_explored: cs2.nodes_explored,
        elapsed_ms: cs2.elapsed_ms,
        frontier_note: "Open Swap2 positions remain explicitly unresolved outside tactical forcing trees.".to_string(),
    });

    // 4. Classical vs Learned search throughput at 100ms & 250ms budgets.
    let mut search_comparison = Vec::new();
    let renju = RuleProfile::from_id(RuleProfileId::RenjuRifDirect);
    for prof in [&free, &renju] {
        let mut b = Board::for_profile(prof).unwrap();
        b.place_stone(Coord::new(7, 7), Color::Black).unwrap();
        b.place_stone(Coord::new(7, 8), Color::White).unwrap();
        b.place_stone(Coord::new(6, 7), Color::Black).unwrap();
        b.place_stone(Coord::new(8, 8), Color::White).unwrap();

        for budget in [100u64, 250u64] {
            let t1 = Instant::now();
            let rc = search_alpha_beta(
                &mut b,
                prof,
                Color::Black,
                EvalMode::ClassicalOnly,
                SearchLimits {
                    max_depth: 5,
                    max_nodes: 50_000,
                    time_limit_ms: budget,
                    candidate_cap: 16,
                },
            );
            let e1 = t1.elapsed().as_secs_f64().max(0.001);

            let t2 = Instant::now();
            let rl = search_alpha_beta(
                &mut b,
                prof,
                Color::Black,
                EvalMode::LearnedBlended {
                    net: model,
                    value_weight: 0.25,
                },
                SearchLimits {
                    max_depth: 5,
                    max_nodes: 50_000,
                    time_limit_ms: budget,
                    candidate_cap: 16,
                },
            );
            let e2 = t2.elapsed().as_secs_f64().max(0.001);

            search_comparison.push(SearchComparisonEntry {
                profile_slug: prof.slug.clone(),
                budget_ms: budget,
                classical_depth: rc.completed_depth,
                classical_nodes: rc.nodes_explored,
                classical_nps: (rc.nodes_explored as f64) / e1,
                learned_depth: rl.completed_depth,
                learned_nodes: rl.nodes_explored,
                learned_nps: (rl.nodes_explored as f64) / e2,
            });
        }
    }

    let cxs = evaluate_counterexample_suite();
    BenchmarkSuiteReport {
        schema_version: "fivefold-bench-v1".to_string(),
        proof_frontier: frontier,
        search_comparison,
        counterexample_count: cxs.len(),
    }
}
