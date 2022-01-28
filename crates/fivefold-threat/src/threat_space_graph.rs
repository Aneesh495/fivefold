use std::collections::{HashMap, HashSet};
use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Color, Coord, RuleProfile};

use crate::threat::analyze_threats;

/// Directed edge connecting two threats via shared gain/rest or gain/cost cells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreatSpaceEdge {
    pub from_square: Coord,
    pub to_square: Coord,
    pub edge_kind: String,
    pub shared_squares: Vec<Coord>,
}

/// Complete threat-space dependency graph and Graphviz DOT representation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreatSpaceGraph {
    pub attacker: Color,
    pub node_count: usize,
    pub edge_count: usize,
    pub edges: Vec<ThreatSpaceEdge>,
    pub hitting_set_defenses: Vec<Coord>,
    pub dot_source: String,
}

/// Constructs a threat dependency graph + greedy minimum hitting-set defense cover over all
/// active threats for `attacker` on `board`.
pub fn build_threat_space_graph(
    board: &mut Board,
    profile: &RuleProfile,
    attacker: Color,
) -> ThreatSpaceGraph {
    let n = board.size();
    let ta = analyze_threats(board, profile, attacker);
    let mut edges = Vec::new();
    let mut dot = String::from("digraph ThreatSpace {\n  rankdir=LR;\n");

    let mut nodes = HashSet::new();
    for t in &ta.attacker_threats {
        nodes.insert(t.gain_square);
        dot.push_str(&format!(
            "  \"{}\"[label=\"{}\\n{:?}\"];\n",
            t.gain_square.to_algebraic(n),
            t.gain_square.to_algebraic(n),
            t.category
        ));
    }

    for dep in &ta.dependencies {
        nodes.insert(dep.prerequisite_gain);
        nodes.insert(dep.dependent_gain);
        let kind = if dep.has_conflict {
            "conflict"
        } else {
            "unlocks"
        };
        dot.push_str(&format!(
            "  \"{}\" -> \"{}\"[label=\"{}\"];\n",
            dep.prerequisite_gain.to_algebraic(n),
            dep.dependent_gain.to_algebraic(n),
            kind
        ));
        edges.push(ThreatSpaceEdge {
            from_square: dep.prerequisite_gain,
            to_square: dep.dependent_gain,
            edge_kind: kind.to_string(),
            shared_squares: dep.shared_squares.clone(),
        });
    }
    dot.push_str("}\n");

    // Greedy hitting set covering every attacker threat cost+gain square.
    let mut uncovered: Vec<HashSet<Coord>> = ta
        .attacker_threats
        .iter()
        .map(|t| {
            let mut s: HashSet<Coord> = t.cost_squares.iter().copied().collect();
            s.insert(t.gain_square);
            s
        })
        .collect();
    let mut hitting_set = Vec::new();

    while !uncovered.is_empty() {
        let mut counts: HashMap<Coord, usize> = HashMap::new();
        for set in &uncovered {
            for &sq in set {
                *counts.entry(sq).or_insert(0) += 1;
            }
        }
        let Some((best_sq, _)) = counts
            .into_iter()
            .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
        else {
            break;
        };
        hitting_set.push(best_sq);
        uncovered.retain(|s| !s.contains(&best_sq));
    }

    ThreatSpaceGraph {
        attacker,
        node_count: nodes.len(),
        edge_count: edges.len(),
        edges,
        hitting_set_defenses: hitting_set,
        dot_source: dot,
    }
}
