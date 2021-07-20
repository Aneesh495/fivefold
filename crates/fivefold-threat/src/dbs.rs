use std::collections::HashSet;
use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Color, Coord, RuleProfile};

use crate::threat::{analyze_threats, ThreatCategory, ThreatInstance};

/// Node in an Allis-style dependency tree representing a chained threat sequence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyNode {
    pub threat: ThreatInstance,
    pub depth: usize,
    pub parent_index: Option<usize>,
    pub accumulated_gains: Vec<Coord>,
    pub accumulated_costs: Vec<Coord>,
}

/// Result of building a dependency forest from a position.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyForestReport {
    pub attacker: Color,
    pub root_threats: usize,
    pub total_nodes: usize,
    pub winning_combination_found: bool,
    pub witness_sequence: Vec<Coord>,
    pub conflict_pairs_pruned: usize,
    pub nodes: Vec<DependencyNode>,
}

/// Checks whether adding `candidate` conflicts with an existing dependency chain:
/// - `candidate.gain_square` cannot overlap any `accumulated_costs` (the defender plays there
///   when defending an ancestor threat under the all-defenses assumption).
/// - `candidate.gain_square` cannot already be in `accumulated_gains`.
#[inline]
fn conflicts_with_chain(
    candidate: &ThreatInstance,
    accumulated_gains: &[Coord],
    accumulated_costs: &[Coord],
) -> bool {
    if accumulated_gains.contains(&candidate.gain_square) {
        return true;
    }
    if accumulated_costs.contains(&candidate.gain_square) {
        return true;
    }
    false
}

/// Runs bounded Allis-style Dependency-Based Threat Expansion (DBS) using the all-defenses
/// reduction: when extending a dependency node, the defender's `cost_squares` are accumulated
/// as white/opponent stones, and new threats unlocked on `rest_squares` (where `gain_square`
/// or `rest_squares` intersect prior `rest_squares`) are explored for double-four or
/// straight-four combinations!
pub fn explore_dependency_forest(
    board: &mut Board,
    profile: &RuleProfile,
    attacker: Color,
    max_depth: usize,
    max_nodes: usize,
) -> DependencyForestReport {
    let defender = attacker.opponent();
    let root_analysis = analyze_threats(board, profile, attacker);
    let mut nodes: Vec<DependencyNode> = Vec::new();
    let mut conflict_pairs_pruned = 0usize;

    for t in &root_analysis.attacker_threats {
        if nodes.len() >= max_nodes {
            break;
        }
        nodes.push(DependencyNode {
            threat: t.clone(),
            depth: 0,
            parent_index: None,
            accumulated_gains: vec![t.gain_square],
            accumulated_costs: t.cost_squares.clone(),
        });
    }

    let root_threats = nodes.len();
    let mut witness_sequence = Vec::new();
    let mut winning_combination_found = false;

    // Immediate winning root check (Five, StraightFour, DoubleFour when opponent has no 5).
    if root_analysis.defender_immediate_fives.is_empty() {
        for n in &nodes {
            if matches!(
                n.threat.category,
                ThreatCategory::ImmediateFive
                    | ThreatCategory::StraightFour
                    | ThreatCategory::DoubleFour
            ) {
                winning_combination_found = true;
                witness_sequence = vec![n.threat.gain_square];
                break;
            }
        }
    } else {
        for n in &nodes {
            if n.threat.category == ThreatCategory::ImmediateFive {
                winning_combination_found = true;
                witness_sequence = vec![n.threat.gain_square];
                break;
            }
        }
    }

    let mut cursor = 0usize;
    while !winning_combination_found && cursor < nodes.len() && nodes.len() < max_nodes {
        let cur = nodes[cursor].clone();
        cursor += 1;
        if cur.depth >= max_depth {
            continue;
        }

        // Apply accumulated gains (attacker) and accumulated costs (defender all-defenses!).
        let mut placed: Vec<(Coord, Color)> = Vec::new();
        let mut valid_apply = true;
        for &g in &cur.accumulated_gains {
            if board.place_stone(g, attacker).is_ok() {
                placed.push((g, attacker));
            } else {
                valid_apply = false;
                break;
            }
        }
        if valid_apply {
            for &c in &cur.accumulated_costs {
                if !cur.accumulated_gains.contains(&c) && board.get(c).is_empty() {
                    if board.place_stone(c, defender).is_ok() {
                        placed.push((c, defender));
                    }
                }
            }
        }

        if valid_apply {
            let sub = analyze_threats(board, profile, attacker);
            let rest_set: HashSet<Coord> = cur.threat.rest_squares.iter().copied().collect();
            for next_t in sub.attacker_threats {
                if conflicts_with_chain(&next_t, &cur.accumulated_gains, &cur.accumulated_costs) {
                    conflict_pairs_pruned += 1;
                    continue;
                }
                // Check dependency: `next_t` interacts with `cur` via rest squares or threat axes.
                let is_dependent = rest_set.contains(&next_t.gain_square)
                    || next_t.rest_squares.iter().any(|s| rest_set.contains(s))
                    || next_t.category.is_four_or_five();
                if !is_dependent {
                    continue;
                }

                let mut next_gains = cur.accumulated_gains.clone();
                next_gains.push(next_t.gain_square);
                let mut next_costs = cur.accumulated_costs.clone();
                for c in &next_t.cost_squares {
                    if !next_costs.contains(c) {
                        next_costs.push(*c);
                    }
                }

                let is_win = sub.defender_immediate_fives.is_empty()
                    && matches!(
                        next_t.category,
                        ThreatCategory::ImmediateFive
                            | ThreatCategory::StraightFour
                            | ThreatCategory::DoubleFour
                    );

                let child_node = DependencyNode {
                    threat: next_t,
                    depth: cur.depth + 1,
                    parent_index: Some(cursor - 1),
                    accumulated_gains: next_gains.clone(),
                    accumulated_costs: next_costs,
                };
                nodes.push(child_node);

                if is_win {
                    winning_combination_found = true;
                    witness_sequence = next_gains;
                    break;
                }
                if nodes.len() >= max_nodes {
                    break;
                }
            }
        }

        // Undo placed stones in reverse order.
        for (coord, _) in placed.into_iter().rev() {
            let _ = board.remove_stone(coord);
        }
    }

    DependencyForestReport {
        attacker,
        root_threats,
        total_nodes: nodes.len(),
        winning_combination_found,
        witness_sequence,
        conflict_pairs_pruned,
        nodes,
    }
}
