use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Color, Coord, RuleProfile, RuleProfileId};

use crate::alphabeta::{search_alpha_beta, EvalMode, SearchLimits};
use crate::aspiration_pvs::{search_aspiration_pvs, AspirationConfig};

/// Performance comparison row across fixed test positions comparing PVS variants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchProfileBenchmarkRow {
    pub fixture_name: String,
    pub profile_slug: String,
    pub pvs_nodes: u64,
    pub pvs_elapsed_ms: u64,
    pub pvs_nps: u64,
    pub aspiration_nodes: u64,
    pub aspiration_elapsed_ms: u64,
    pub aspiration_researches: usize,
    pub agreement_on_top_move: bool,
}

/// Complete search-kernel latency & node-reduction microbenchmark summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchLatencySummary {
    pub fixtures_evaluated: usize,
    pub top_move_agreement_count: usize,
    pub mean_pvs_nps: u64,
    pub rows: Vec<SearchProfileBenchmarkRow>,
}

/// Benchmarks standard `search_alpha_beta` vs `search_aspiration_pvs` across standard Swap2,
/// RIF Renju, and Freestyle tactical test boards.
pub fn run_search_kernel_microbenchmark() -> SearchLatencySummary {
    let cases = [
        (
            "swap2-midgame",
            RuleProfileId::StandardSwap2,
            vec![
                (7, 7, Color::Black),
                (6, 8, Color::White),
                (9, 6, Color::Black),
                (7, 8, Color::White),
                (8, 7, Color::Black),
                (6, 7, Color::White),
            ],
            Color::Black,
        ),
        (
            "renju-kagetsu",
            RuleProfileId::RenjuRifDirect,
            vec![
                (7, 7, Color::Black),
                (6, 7, Color::White),
                (6, 8, Color::Black),
                (8, 8, Color::White),
                (8, 7, Color::Black),
                (9, 6, Color::White),
            ],
            Color::Black,
        ),
        (
            "freestyle-tension",
            RuleProfileId::Freestyle15,
            vec![
                (7, 7, Color::Black),
                (7, 8, Color::White),
                (6, 6, Color::Black),
                (8, 8, Color::White),
                (8, 6, Color::Black),
                (5, 7, Color::White),
            ],
            Color::Black,
        ),
    ];

    let mut rows = Vec::with_capacity(cases.len());
    let mut agreed = 0usize;
    let mut sum_nps = 0u64;

    for (name, pid, stones, to_move) in cases {
        let profile = RuleProfile::from_id(pid);
        let mut b1 = Board::for_profile(&profile).unwrap();
        for &(r, c, col) in &stones {
            let _ = b1.place_stone(Coord::new(r, c), col);
        }
        let mut b2 = b1.clone();

        let pvs = search_alpha_beta(
            &mut b1,
            &profile,
            to_move,
            EvalMode::ClassicalOnly,
            SearchLimits {
                max_depth: 3,
                max_nodes: 4_000,
                time_limit_ms: 250,
                candidate_cap: 14,
            },
        );
        let asp = search_aspiration_pvs(
            &mut b2,
            &profile,
            to_move,
            AspirationConfig {
                max_depth: 3,
                max_nodes: 4_000,
                time_limit_ms: 250,
                ..Default::default()
            },
        );

        let pvs_nps = if pvs.elapsed_ms > 0 {
            (pvs.nodes_explored * 1000) / pvs.elapsed_ms
        } else {
            pvs.nodes_explored * 1000
        };
        sum_nps += pvs_nps;
        let same = pvs.best_move == asp.best_move;
        if same {
            agreed += 1;
        }

        rows.push(SearchProfileBenchmarkRow {
            fixture_name: name.to_string(),
            profile_slug: profile.slug,
            pvs_nodes: pvs.nodes_explored,
            pvs_elapsed_ms: pvs.elapsed_ms,
            pvs_nps,
            aspiration_nodes: asp.nodes_explored,
            aspiration_elapsed_ms: asp.elapsed_ms,
            aspiration_researches: asp.research_count,
            agreement_on_top_move: same,
        });
    }

    let n = rows.len().max(1) as u64;
    SearchLatencySummary {
        fixtures_evaluated: rows.len(),
        top_move_agreement_count: agreed,
        mean_pvs_nps: sum_nps / n,
        rows,
    }
}
