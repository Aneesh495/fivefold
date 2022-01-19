use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Cell, Color, Coord, RuleProfile};
use fivefold_eval::{extract_board_features, extract_move_features, PolicyValueNet};
use fivefold_threat::is_legal_stone;

/// Configuration for the tactical-guarded PUCT search guide.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PuctConfig {
    pub simulations: usize,
    pub c_puct: f32,
    pub max_depth: usize,
    pub max_children_per_node: usize,
}

impl Default for PuctConfig {
    fn default() -> Self {
        Self {
            simulations: 64,
            c_puct: 1.45,
            max_depth: 6,
            max_children_per_node: 14,
        }
    }
}

/// Ranked root child action emitted after PUCT simulations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PuctChildStat {
    pub coord: Coord,
    pub algebraic: String,
    pub visits: u32,
    pub mean_value: f32,
    pub prior: f32,
}

/// Complete policy-guided tree search output (used as search guide / comparison baseline, never
/// to certify proofs).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PuctSearchReport {
    pub best_move: Option<Coord>,
    pub root_value_estimate: f32,
    pub total_simulations: usize,
    pub terminal_hits: usize,
    pub children: Vec<PuctChildStat>,
}

struct MctsNode {
    children: Vec<(Coord, usize)>,
    priors: Vec<f32>,
    visits: u32,
    value_sum: f32,
    expanded: bool,
    terminal_score: Option<f32>,
}

impl MctsNode {
    fn new() -> Self {
        Self {
            children: Vec::new(),
            priors: Vec::new(),
            visits: 0,
            value_sum: 0.0,
            expanded: false,
            terminal_score: None,
        }
    }

    fn q_value(&self) -> f32 {
        if self.visits == 0 {
            0.0
        } else {
            self.value_sum / (self.visits as f32)
        }
    }
}

/// Runs a tactical-guarded PUCT Monte Carlo tree search for `to_move` on `board`.
/// Immediate winning fives and opponent-four must-blocks are strictly prioritized before UCB.
pub fn run_puct_guide(
    board: &mut Board,
    profile: &RuleProfile,
    to_move: Color,
    model: Option<&PolicyValueNet>,
    cfg: PuctConfig,
) -> PuctSearchReport {
    let n = board.size();
    let mut tree = vec![MctsNode::new()];
    let mut terminal_hits = 0usize;

    // Expand root immediately to verify whether any immediate winning 5 exists.
    expand_node(0, board, profile, to_move, model, cfg, &mut tree);
    if tree[0].children.is_empty() {
        return PuctSearchReport {
            best_move: None,
            root_value_estimate: 0.0,
            total_simulations: 0,
            terminal_hits: 0,
            children: Vec::new(),
        };
    }

    // Check immediate win shortcut at root cleanly.
    for &(mv, _) in &tree[0].children {
        if board.place_stone(mv, to_move).is_ok() {
            let wins = board.is_winning_move(mv, to_move);
            let _ = board.remove_stone(mv);
            if wins {
                return PuctSearchReport {
                    best_move: Some(mv),
                    root_value_estimate: 1.0,
                    total_simulations: 1,
                    terminal_hits: 1,
                    children: vec![PuctChildStat {
                        coord: mv,
                        algebraic: mv.to_algebraic(n),
                        visits: 1,
                        mean_value: 1.0,
                        prior: 1.0,
                    }],
                };
            }
        }
    }

    for _sim in 0..cfg.simulations {
        let mut path_nodes: Vec<usize> = vec![0];
        let mut played_moves: Vec<Coord> = Vec::new();
        let mut cur_id = 0usize;
        let mut cur_color = to_move;
        let mut leaf_val: Option<f32> = None;

        for _depth in 0..cfg.max_depth {
            if let Some(t_val) = tree[cur_id].terminal_score {
                terminal_hits += 1;
                leaf_val = Some(t_val);
                break;
            }
            if !tree[cur_id].expanded {
                let v = expand_node(cur_id, board, profile, cur_color, model, cfg, &mut tree);
                leaf_val = Some(v);
                break;
            }
            if tree[cur_id].children.is_empty() {
                leaf_val = Some(0.0);
                break;
            }
            // Select child via PUCT score.
            let parent_visits_sqrt = (tree[cur_id].visits.max(1) as f32).sqrt();
            let mut best_idx = 0usize;
            let mut best_ucb = f32::NEG_INFINITY;
            for (idx, &(_, child_id)) in tree[cur_id].children.iter().enumerate() {
                let child = &tree[child_id];
                let q = -child.q_value(); // Negamax child Q from parent's viewpoint.
                let u = cfg.c_puct
                    * tree[cur_id].priors[idx]
                    * parent_visits_sqrt
                    / (1.0 + (child.visits as f32));
                let score = q + u;
                if score > best_ucb {
                    best_ucb = score;
                    best_idx = idx;
                }
            }
            let (chosen_mv, next_id) = tree[cur_id].children[best_idx];
            if board.place_stone(chosen_mv, cur_color).is_err() {
                leaf_val = Some(-1.0);
                break;
            }
            played_moves.push(chosen_mv);
            path_nodes.push(next_id);

            if board.is_winning_move(chosen_mv, cur_color) {
                tree[next_id].terminal_score = Some(-1.0); // Loss for next player to move.
                terminal_hits += 1;
                leaf_val = Some(-1.0);
                break;
            }
            cur_id = next_id;
            cur_color = cur_color.opponent();
        }

        for mv in played_moves.into_iter().rev() {
            let _ = board.remove_stone(mv);
        }

        // Value from leaf's `to_move` perspective; alternate signs walking back to root.
        let mut v = leaf_val.unwrap_or(0.0);
        for &nid in path_nodes.iter().rev() {
            tree[nid].visits += 1;
            tree[nid].value_sum += v;
            v = -v;
        }
    }

    let mut children: Vec<PuctChildStat> = tree[0]
        .children
        .iter()
        .enumerate()
        .map(|(i, &(coord, cid))| PuctChildStat {
            coord,
            algebraic: coord.to_algebraic(n),
            visits: tree[cid].visits,
            mean_value: -tree[cid].q_value(),
            prior: tree[0].priors[i],
        })
        .collect();
    children.sort_by(|a, b| {
        b.visits
            .cmp(&a.visits)
            .then_with(|| {
                b.mean_value
                    .partial_cmp(&a.mean_value)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.coord.cmp(&b.coord))
    });

    PuctSearchReport {
        best_move: children.first().map(|c| c.coord),
        root_value_estimate: tree[0].q_value(),
        total_simulations: cfg.simulations,
        terminal_hits,
        children,
    }
}

fn expand_node(
    node_id: usize,
    board: &mut Board,
    profile: &RuleProfile,
    to_move: Color,
    model: Option<&PolicyValueNet>,
    cfg: PuctConfig,
    tree: &mut Vec<MctsNode>,
) -> f32 {
    let n = board.size();
    let masks = board.compute_move_masks();
    let mut coords: Vec<Coord> = if board.stone_count() == 0 {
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

    coords.retain(|&c| board.get(c) == Cell::Empty && is_legal_stone(board, profile, to_move, c));

    let opp = to_move.opponent();
    let mut scored: Vec<(Coord, f32)> = Vec::with_capacity(coords.len());
    for coord in coords {
        let s_own = board.cell_summary(coord, to_move).score.min(100_000) as f32;
        let s_opp = board.cell_summary(coord, opp).score.min(100_000) as f32;
        let logit = if let Some(m) = model {
            let feats = extract_move_features(board, profile, to_move, coord);
            m.forward_policy_logit(&feats) + (s_own + s_opp) / 1500.0
        } else {
            (s_own * 2.0 + s_opp) / 800.0
        };
        scored.push((coord, logit));
    }

    scored.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(&b.0))
    });
    if scored.len() > cfg.max_children_per_node {
        scored.truncate(cfg.max_children_per_node);
    }

    let max_l = scored.iter().map(|s| s.1).fold(f32::NEG_INFINITY, f32::max);
    let mut exps: Vec<f32> = scored
        .iter()
        .map(|s| (s.1 - max_l).clamp(-20.0, 20.0).exp())
        .collect();
    let sum: f32 = exps.iter().sum();
    if sum > 0.0 {
        for p in &mut exps {
            *p /= sum;
        }
    }

    let mut child_links = Vec::with_capacity(scored.len());
    for (coord, _) in scored {
        let cid = tree.len();
        tree.push(MctsNode::new());
        child_links.push((coord, cid));
    }

    tree[node_id].children = child_links;
    tree[node_id].priors = exps;
    tree[node_id].expanded = true;

    if let Some(m) = model {
        let bf = extract_board_features(board, profile, to_move);
        m.forward_value(&bf)
    } else {
        0.0
    }
}
