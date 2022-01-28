use std::collections::{HashMap, HashSet};
use serde::{Deserialize, Serialize};

use crate::certificate::{ProofCertificate, ProofDagNode, ProofNodeKind, ProofStatus};
use crate::threat::ReductionLemma;

/// Structural lint issue discovered during certificate invariant inspection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProofLintIssue {
    pub node_id: Option<u32>,
    pub code: String,
    pub message: String,
}

/// Result of static topological & invariant linting on a `ProofCertificate`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProofLintReport {
    pub certificate_id: String,
    pub nodes_inspected: usize,
    pub edges_inspected: usize,
    pub issues: Vec<ProofLintIssue>,
    pub clean: bool,
}

/// Runs fast structural & epistemic consistency checks on `cert` (acyclic DAG, unique IDs,
/// reachable from root, non-empty AND-node branching when non-terminal, counter-win check flags,
/// and strict prohibition of `HeuristicCutoff` inside claimed `ProvedWin`/`ProvedLoss`).
pub fn lint_proof_certificate_invariants(cert: &ProofCertificate) -> ProofLintReport {
    let mut issues = Vec::new();
    let mut id_map: HashMap<u32, &ProofDagNode> = HashMap::new();
    let mut edges_inspected = 0usize;

    for node in &cert.dag.nodes {
        if id_map.insert(node.id, node).is_some() {
            issues.push(ProofLintIssue {
                node_id: Some(node.id),
                code: "duplicate_node_id".to_string(),
                message: format!("duplicate node ID #{} in ProofDag", node.id),
            });
        }
    }

    if !id_map.contains_key(&cert.dag.root_id) {
        issues.push(ProofLintIssue {
            node_id: Some(cert.dag.root_id),
            code: "missing_root".to_string(),
            message: format!("root ID #{} missing from node table", cert.dag.root_id),
        });
        return ProofLintReport {
            certificate_id: cert.certificate_id.clone(),
            nodes_inspected: cert.dag.nodes.len(),
            edges_inspected: 0,
            issues,
            clean: false,
        };
    }

    let claimed_proved = matches!(
        cert.status,
        ProofStatus::ProvedWin { .. } | ProofStatus::ProvedLoss { .. } | ProofStatus::ProvedDraw
    );

    // Cycle detection + reachability + epistemic lemma validation.
    let mut perm_mark = HashSet::new();
    let mut temp_mark = HashSet::new();
    dfs_lint(
        cert.dag.root_id,
        claimed_proved,
        &id_map,
        &mut temp_mark,
        &mut perm_mark,
        &mut edges_inspected,
        &mut issues,
    );

    if perm_mark.len() < id_map.len() {
        issues.push(ProofLintIssue {
            node_id: None,
            code: "unreachable_nodes".to_string(),
            message: format!(
                "{} DAG nodes are unreachable from root #{}",
                id_map.len() - perm_mark.len(),
                cert.dag.root_id
            ),
        });
    }

    let clean = issues.is_empty();
    ProofLintReport {
        certificate_id: cert.certificate_id.clone(),
        nodes_inspected: cert.dag.nodes.len(),
        edges_inspected,
        issues,
        clean,
    }
}

fn dfs_lint(
    node_id: u32,
    claimed_proved: bool,
    id_map: &HashMap<u32, &ProofDagNode>,
    temp_mark: &mut HashSet<u32>,
    perm_mark: &mut HashSet<u32>,
    edges_inspected: &mut usize,
    issues: &mut Vec<ProofLintIssue>,
) {
    if perm_mark.contains(&node_id) {
        return;
    }
    if !temp_mark.insert(node_id) {
        issues.push(ProofLintIssue {
            node_id: Some(node_id),
            code: "dag_cycle".to_string(),
            message: format!("cycle detected reaching node #{node_id}"),
        });
        return;
    }

    if let Some(&node) = id_map.get(&node_id) {
        if claimed_proved && node.reduction_lemma == ReductionLemma::HeuristicCutoff {
            issues.push(ProofLintIssue {
                node_id: Some(node_id),
                code: "heuristic_lemma_in_proved_dag".to_string(),
                message: "HeuristicCutoff cannot appear inside a certified win/loss/draw proof"
                    .to_string(),
            });
        }
        if node.node_kind == ProofNodeKind::OrNode && node.children.is_empty() {
            issues.push(ProofLintIssue {
                node_id: Some(node_id),
                code: "empty_or_node".to_string(),
                message: "non-terminal OrNode has zero children".to_string(),
            });
        }
        for edge in &node.children {
            *edges_inspected += 1;
            if !edge.opponent_counterwin_checked && claimed_proved {
                issues.push(ProofLintIssue {
                    node_id: Some(node_id),
                    code: "unchecked_counterwin".to_string(),
                    message: format!("edge to child #{} lacks counterwin check", edge.child_id),
                });
            }
            if !id_map.contains_key(&edge.child_id) {
                issues.push(ProofLintIssue {
                    node_id: Some(node_id),
                    code: "dangling_child".to_string(),
                    message: format!("edge targets missing node #{}", edge.child_id),
                });
            } else {
                dfs_lint(
                    edge.child_id,
                    claimed_proved,
                    id_map,
                    temp_mark,
                    perm_mark,
                    edges_inspected,
                    issues,
                );
            }
        }
    }

    temp_mark.remove(&node_id);
    perm_mark.insert(node_id);
}
