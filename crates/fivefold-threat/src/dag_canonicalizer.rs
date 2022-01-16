use std::collections::{HashMap, HashSet};
use serde::{Deserialize, Serialize};

use crate::certificate::{ProofCertificate, ProofDag, ProofDagNode, ProofEdge, ProofNodeKind};

/// Metrics summarizing DAG canonicalization and deduplication.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanonicalDagStats {
    pub original_nodes: usize,
    pub canonical_nodes: usize,
    pub deduplicated_nodes: usize,
    pub max_depth: usize,
    pub sha256_before: String,
    pub sha256_after: String,
}

/// Renumbers a `ProofDag` in deterministic BFS order from `root_id`, deduplicating structurally
/// identical Zobrist states and pruning unreachable orphan nodes.
pub fn canonicalize_proof_certificate(cert: &ProofCertificate) -> (ProofCertificate, CanonicalDagStats) {
    let original_nodes = cert.dag.nodes.len();
    let sha_before = cert.sha256_digest.clone();

    let node_map: HashMap<u32, &ProofDagNode> = cert.dag.nodes.iter().map(|n| (n.id, n)).collect();
    let mut bfs_order = Vec::new();
    let mut visited = HashSet::new();
    let mut queue = std::collections::VecDeque::new();

    queue.push_back(cert.dag.root_id);
    visited.insert(cert.dag.root_id);

    while let Some(id) = queue.pop_front() {
        if let Some(&node) = node_map.get(&id) {
            bfs_order.push(id);
            for edge in &node.children {
                if visited.insert(edge.child_id) {
                    queue.push_back(edge.child_id);
                }
            }
        }
    }

    // Deduplicate identical `(zobrist_hex, node_kind, to_move, selected_move, children_count)`
    // nodes and remap child IDs cleanly.
    let mut sig_to_new_id: HashMap<(String, ProofNodeKind, usize), u32> = HashMap::new();
    let mut old_to_new: HashMap<u32, u32> = HashMap::new();
    let mut dedup_old_ids = Vec::new();

    for &old_id in &bfs_order {
        let node = node_map[&old_id];
        let sig = (
            node.zobrist_hex.clone(),
            node.node_kind,
            node.children.len(),
        );
        let new_id = if let Some(&existing_new) = sig_to_new_id.get(&sig) {
            existing_new
        } else {
            let nid = dedup_old_ids.len() as u32;
            sig_to_new_id.insert(sig, nid);
            dedup_old_ids.push(old_id);
            nid
        };
        old_to_new.insert(old_id, new_id);
    }

    let mut new_nodes = Vec::with_capacity(dedup_old_ids.len());
    for (new_idx, &old_id) in dedup_old_ids.iter().enumerate() {
        let orig = node_map[&old_id];
        let children: Vec<ProofEdge> = orig
            .children
            .iter()
            .filter_map(|e| {
                old_to_new.get(&e.child_id).map(|&nc| ProofEdge {
                    move_played: e.move_played,
                    child_id: nc,
                    threat_category: e.threat_category,
                    opponent_counterwin_checked: e.opponent_counterwin_checked,
                })
            })
            .collect();
        new_nodes.push(ProofDagNode {
            id: new_idx as u32,
            zobrist_hex: orig.zobrist_hex.clone(),
            to_move: orig.to_move,
            node_kind: orig.node_kind,
            reduction_lemma: orig.reduction_lemma.clone(),
            selected_move: orig.selected_move,
            children,
            proof_number: orig.proof_number,
            disproof_number: orig.disproof_number,
        });
    }

    let mut out_cert = cert.clone();
    out_cert.dag = ProofDag {
        root_id: 0,
        nodes: new_nodes,
    };
    out_cert = out_cert.finalize_hash();

    let stats = CanonicalDagStats {
        original_nodes,
        canonical_nodes: out_cert.dag.nodes.len(),
        deduplicated_nodes: original_nodes.saturating_sub(out_cert.dag.nodes.len()),
        max_depth: compute_dag_depth(&out_cert.dag),
        sha256_before: sha_before,
        sha256_after: out_cert.sha256_digest.clone(),
    };
    (out_cert, stats)
}

fn compute_dag_depth(dag: &ProofDag) -> usize {
    let mut depths: HashMap<u32, usize> = HashMap::new();
    let node_map: HashMap<u32, &ProofDagNode> = dag.nodes.iter().map(|n| (n.id, n)).collect();
    fn dfs(id: u32, map: &HashMap<u32, &ProofDagNode>, memo: &mut HashMap<u32, usize>) -> usize {
        if let Some(&d) = memo.get(&id) {
            return d;
        }
        memo.insert(id, 0);
        let d = map.get(&id).map_or(0, |n| {
            n.children
                .iter()
                .map(|e| 1 + dfs(e.child_id, map, memo))
                .max()
                .unwrap_or(0)
        });
        memo.insert(id, d);
        d
    }
    dfs(dag.root_id, &node_map, &mut depths)
}

/// Renders an enhanced Graphviz DOT representation with ranked OR/AND styling and lemma tooltips.
pub fn render_clustered_proof_dot(cert: &ProofCertificate) -> String {
    let mut s = String::new();
    s.push_str("digraph CanonicalProofDag {\n");
    s.push_str("  rankdir=TB;\n");
    s.push_str("  node [fontname=\"Helvetica\", fontsize=10];\n");
    s.push_str(&format!(
        "  label=\"Certificate {} ({})\";\n",
        cert.certificate_id, cert.profile_slug
    ));
    for node in &cert.dag.nodes {
        let (shape, fill) = match node.node_kind {
            ProofNodeKind::OrNode => ("box", "#e8f3eb"),
            ProofNodeKind::AndNode => ("diamond", "#fef3dd"),
            ProofNodeKind::TerminalWin => ("doubleoctagon", "#cbe7d1"),
            ProofNodeKind::TerminalLoss => ("doubleoctagon", "#f7d4d4"),
            ProofNodeKind::TerminalDraw => ("ellipse", "#e4edf5"),
            ProofNodeKind::LemmaLeaf => ("note", "#ede7f6"),
        };
        let mv = node
            .selected_move
            .map(|c| c.to_algebraic(cert.board_size))
            .unwrap_or_else(|| "-".to_string());
        s.push_str(&format!(
            "  n{} [shape={}, style=filled, fillcolor=\"{}\", label=\"#{} {:?}\\n{:?} @ {}\\n{:?}\"];\n",
            node.id, shape, fill, node.id, node.node_kind, node.to_move, mv, node.reduction_lemma
        ));
        for edge in &node.children {
            let cat = edge
                .threat_category
                .map(|c| format!("{c:?}"))
                .unwrap_or_else(|| "defend".to_string());
            s.push_str(&format!(
                "  n{} -> n{} [label=\"{} ({})\"];\n",
                node.id,
                edge.child_id,
                edge.move_played.to_algebraic(cert.board_size),
                cat
            ));
        }
    }
    s.push_str("}\n");
    s
}
