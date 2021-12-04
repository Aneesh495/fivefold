use std::collections::HashMap;
use serde::{Deserialize, Serialize};

use crate::certificate::{ProofCertificate, ProofDagNode, ProofNodeKind, ProofStatus};
use crate::threat::ReductionLemma;

/// Per-lemma occurrence and node metrics extracted from a verified `ProofCertificate`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LemmaAuditCount {
    pub lemma: ReductionLemma,
    pub occurrences: usize,
    pub sample_node_ids: Vec<u32>,
}

/// Structured proof-audit report suitable for UI inspection, CLI export, and regression diffs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProofAuditReport {
    pub certificate_id: String,
    pub profile_slug: String,
    pub status_label: String,
    pub total_dag_nodes: usize,
    pub or_nodes: usize,
    pub and_nodes: usize,
    pub terminal_nodes: usize,
    pub max_depth: usize,
    pub avg_and_branching: f64,
    pub sha256_valid: bool,
    pub lemma_histogram: Vec<LemmaAuditCount>,
    pub topological_order: Vec<u32>,
    pub markdown_summary: String,
}

/// Computes structural metrics, topological order, SHA-256 self-check, and Markdown report
/// over `cert`.
pub fn audit_proof_certificate_structure(cert: &ProofCertificate) -> ProofAuditReport {
    let sha256_valid = cert.compute_sha256() == cert.sha256_digest;
    let node_map: HashMap<u32, &ProofDagNode> = cert.dag.nodes.iter().map(|n| (n.id, n)).collect();

    let mut or_nodes = 0usize;
    let mut and_nodes = 0usize;
    let mut terminal_nodes = 0usize;
    let mut and_edges = 0usize;
    let mut lemma_map: HashMap<ReductionLemma, Vec<u32>> = HashMap::new();

    for node in &cert.dag.nodes {
        match node.node_kind {
            ProofNodeKind::OrNode => or_nodes += 1,
            ProofNodeKind::AndNode => {
                and_nodes += 1;
                and_edges += node.children.len();
            }
            ProofNodeKind::TerminalWin
            | ProofNodeKind::TerminalLoss
            | ProofNodeKind::TerminalDraw
            | ProofNodeKind::LemmaLeaf => terminal_nodes += 1,
        }
        lemma_map
            .entry(node.reduction_lemma.clone())
            .or_default()
            .push(node.id);
    }

    let avg_and_branching = if and_nodes > 0 {
        and_edges as f64 / and_nodes as f64
    } else {
        0.0
    };

    let mut lemma_histogram: Vec<LemmaAuditCount> = lemma_map
        .into_iter()
        .map(|(lemma, mut ids)| {
            ids.sort_unstable();
            let occ = ids.len();
            ids.truncate(5);
            LemmaAuditCount {
                lemma,
                occurrences: occ,
                sample_node_ids: ids,
            }
        })
        .collect();
    lemma_histogram.sort_by(|a, b| b.occurrences.cmp(&a.occurrences));

    let mut topo = Vec::with_capacity(cert.dag.nodes.len());
    let mut visited = HashMap::new();
    let max_depth = dfs_depth_and_topo(cert.dag.root_id, &node_map, &mut visited, &mut topo);
    topo.reverse();

    let status_label = match &cert.status {
        ProofStatus::ProvedWin {
            winner,
            depth_bound,
            winning_move,
        } => {
            let mv_s = winning_move
                .map(|m| m.to_algebraic(cert.board_size))
                .unwrap_or_else(|| "-".to_string());
            format!("ProvedWin({winner:?}, depth={depth_bound}, root_move={mv_s})")
        }
        ProofStatus::ProvedLoss { loser, depth_bound } => {
            format!("ProvedLoss({loser:?}, depth={depth_bound})")
        }
        ProofStatus::ProvedDraw => "ProvedDraw".to_string(),
        ProofStatus::Unresolved {
            reason,
            nodes_explored,
            ..
        } => format!("Unresolved({reason:?}, nodes={nodes_explored})"),
    };

    let mut md = String::new();
    md.push_str(&format!("# Proof Audit: {}\n\n", cert.certificate_id));
    md.push_str(&format!("- Profile: `{}` (v{})\n", cert.profile_slug, cert.profile_version));
    md.push_str(&format!("- Status: `{status_label}`\n"));
    md.push_str(&format!("- SHA-256 Digest Valid: `{sha256_valid}`\n"));
    md.push_str(&format!(
        "- DAG Nodes: `{}` (OR: `{}`, AND: `{}`, Terminal: `{}`)\n",
        cert.dag.nodes.len(),
        or_nodes,
        and_nodes,
        terminal_nodes
    ));
    md.push_str(&format!(
        "- Max Depth: `{max_depth}` | Avg AND Branching: `{avg_and_branching:.2}`\n\n"
    ));
    md.push_str("## Reduction Lemmas\n");
    for item in &lemma_histogram {
        md.push_str(&format!(
            "- `{:?}`: {} nodes (samples {:?})\n",
            item.lemma, item.occurrences, item.sample_node_ids
        ));
    }

    ProofAuditReport {
        certificate_id: cert.certificate_id.clone(),
        profile_slug: cert.profile_slug.clone(),
        status_label,
        total_dag_nodes: cert.dag.nodes.len(),
        or_nodes,
        and_nodes,
        terminal_nodes,
        max_depth,
        avg_and_branching,
        sha256_valid,
        lemma_histogram,
        topological_order: topo,
        markdown_summary: md,
    }
}

fn dfs_depth_and_topo(
    node_id: u32,
    node_map: &HashMap<u32, &ProofDagNode>,
    visited: &mut HashMap<u32, usize>,
    post_order: &mut Vec<u32>,
) -> usize {
    if let Some(&cached_d) = visited.get(&node_id) {
        return cached_d;
    }
    visited.insert(node_id, 0);
    let Some(&node) = node_map.get(&node_id) else {
        return 0;
    };
    let mut max_child = 0usize;
    for edge in &node.children {
        let cd = dfs_depth_and_topo(edge.child_id, node_map, visited, post_order) + 1;
        if cd > max_child {
            max_child = cd;
        }
    }
    visited.insert(node_id, max_child);
    post_order.push(node_id);
    max_child
}
