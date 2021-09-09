use std::collections::{HashMap, HashSet};
use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Color, Coord, RuleProfile};

use crate::certificate::{ProofCertificate, ProofNodeKind};
use crate::threat::{analyze_threats, ThreatCategory, ThreatInstance};

/// Pairwise interaction between two attacker threats on the board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreatPairRelation {
    pub a_gain: Coord,
    pub b_gain: Coord,
    pub shares_rest_square: bool,
    pub mutually_conflicting: bool,
    pub shared_cost_squares: Vec<Coord>,
}

/// Minimum defensive hitting-set analysis over a set of threats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefenseCoverAnalysis {
    pub attacker: Color,
    pub threat_count: usize,
    pub minimum_cover_size: usize,
    pub covering_squares: Vec<Coord>,
    pub unblockable_by_single_move: bool,
}

/// Builds the full pairwise interaction matrix across all active attacker threats.
pub fn build_threat_interaction_matrix(threats: &[ThreatInstance]) -> Vec<ThreatPairRelation> {
    let mut out = Vec::new();
    for i in 0..threats.len() {
        let a = &threats[i];
        let rest_a: HashSet<Coord> = a.rest_squares.iter().copied().collect();
        let cost_a: HashSet<Coord> = a.cost_squares.iter().copied().collect();
        for b in threats.iter().skip(i + 1) {
            let rest_b: HashSet<Coord> = b.rest_squares.iter().copied().collect();
            let cost_b: HashSet<Coord> = b.cost_squares.iter().copied().collect();

            let shares_rest_square = rest_a.contains(&b.gain_square)
                || rest_b.contains(&a.gain_square)
                || !rest_a.is_disjoint(&rest_b);
            let mutually_conflicting =
                cost_a.contains(&b.gain_square) || cost_b.contains(&a.gain_square);
            let mut shared_cost_squares: Vec<Coord> = cost_a.intersection(&cost_b).copied().collect();
            shared_cost_squares.sort();

            if shares_rest_square || mutually_conflicting || !shared_cost_squares.is_empty() {
                out.push(ThreatPairRelation {
                    a_gain: a.gain_square,
                    b_gain: b.gain_square,
                    shares_rest_square,
                    mutually_conflicting,
                    shared_cost_squares,
                });
            }
        }
    }
    out
}

/// Computes a greedy + exact-pair defensive cover set over active forcing threats to determine
/// whether a single defensive move can cover all urgent threats.
pub fn analyze_defense_cover(
    board: &mut Board,
    profile: &RuleProfile,
    attacker: Color,
) -> DefenseCoverAnalysis {
    let analysis = analyze_threats(board, profile, attacker);
    let urgent: Vec<ThreatInstance> = analysis
        .attacker_threats
        .into_iter()
        .filter(|t| {
            matches!(
                t.category,
                ThreatCategory::ImmediateFive
                    | ThreatCategory::StraightFour
                    | ThreatCategory::DoubleFour
                    | ThreatCategory::ClosedFour
            )
        })
        .collect();

    if urgent.is_empty() {
        return DefenseCoverAnalysis {
            attacker,
            threat_count: 0,
            minimum_cover_size: 0,
            covering_squares: Vec::new(),
            unblockable_by_single_move: false,
        };
    }

    // Check if there exists a single square covering all urgent threats.
    let mut all_squares: HashMap<Coord, usize> = HashMap::new();
    for t in &urgent {
        let mut uniq: HashSet<Coord> = t.cost_squares.iter().copied().collect();
        if t.category == ThreatCategory::ImmediateFive {
            uniq.insert(t.gain_square);
        }
        for s in uniq {
            *all_squares.entry(s).or_insert(0) += 1;
        }
    }

    if let Some((&sq, _)) = all_squares.iter().find(|(_, &cnt)| cnt == urgent.len()) {
        return DefenseCoverAnalysis {
            attacker,
            threat_count: urgent.len(),
            minimum_cover_size: 1,
            covering_squares: vec![sq],
            unblockable_by_single_move: false,
        };
    }

    // Greedy hitting set over remaining threats.
    let mut uncovered: Vec<HashSet<Coord>> = urgent
        .iter()
        .map(|t| {
            let mut set: HashSet<Coord> = t.cost_squares.iter().copied().collect();
            if t.category == ThreatCategory::ImmediateFive {
                set.insert(t.gain_square);
            }
            set
        })
        .collect();

    let mut chosen = Vec::new();
    while !uncovered.is_empty() {
        let mut counts: HashMap<Coord, usize> = HashMap::new();
        for set in &uncovered {
            for &s in set {
                *counts.entry(s).or_insert(0) += 1;
            }
        }
        let Some((&best_sq, _)) = counts
            .iter()
            .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
        else {
            break;
        };
        chosen.push(best_sq);
        uncovered.retain(|set| !set.contains(&best_sq));
    }

    DefenseCoverAnalysis {
        attacker,
        threat_count: urgent.len(),
        minimum_cover_size: chosen.len(),
        covering_squares: chosen,
        unblockable_by_single_move: uncovered.is_empty() && urgent.len() > 1,
    }
}

/// Renders a `ProofCertificate`'s DAG as an editable Graphviz `.dot` diagram.
pub fn export_proof_dag_dot(cert: &ProofCertificate) -> String {
    let n = cert.board_size;
    let mut out = String::new();
    out.push_str("digraph ProofDag {\n");
    out.push_str("  graph [rankdir=TB, bgcolor=\"white\", fontname=\"Helvetica\"];\n");
    out.push_str("  node [shape=box, style=\"rounded,filled\", fontname=\"Helvetica\", fontsize=10];\n");
    for node in &cert.dag.nodes {
        let fill = match node.node_kind {
            ProofNodeKind::OrNode => "#e6f2fa",
            ProofNodeKind::AndNode => "#fdf2e6",
            ProofNodeKind::TerminalWin => "#dcf5e6",
            ProofNodeKind::TerminalLoss => "#fbe4e4",
            ProofNodeKind::TerminalDraw => "#efefef",
            ProofNodeKind::LemmaLeaf => "#f4eef8",
        };
        let short_z = &node.zobrist_hex[..node.zobrist_hex.len().min(8)];
        let sel = node
            .selected_move
            .map(|c| c.to_algebraic(n))
            .unwrap_or_else(|| "-".to_string());
        out.push_str(&format!(
            "  n{} [fillcolor=\"{}\", label=\"#{} {:?}\\n{:?} sel={} z={}\"];\n",
            node.id, fill, node.id, node.node_kind, node.to_move, sel, short_z
        ));
    }
    for node in &cert.dag.nodes {
        for edge in &node.children {
            let mv = edge.move_played.to_algebraic(n);
            let tag = edge
                .threat_category
                .map(|c| format!(" ({c:?})"))
                .unwrap_or_default();
            out.push_str(&format!(
                "  n{} -> n{} [label=\"{}{}\"];\n",
                node.id, edge.child_id, mv, tag
            ));
        }
    }
    out.push_str("}\n");
    out
}
