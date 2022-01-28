use std::collections::HashMap;
use serde::{Deserialize, Serialize};

use crate::certificate::{ProofCertificate, ProofDag, ProofDagNode, ProofEdge, ProofNodeKind, ProofStatus};
use crate::proof_serializer::extract_proof_variations;

/// Compression & human-readable narration output derived from a verified `ProofCertificate`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProofNarrationReport {
    pub certificate_id: String,
    pub nodes_before_sharing: usize,
    pub nodes_after_sharing: usize,
    pub winning_line_count: usize,
    pub step_by_step_story: Vec<String>,
}

/// Deduplicates identical post-order subtrees in `cert.dag` (hash-consing by Zobrist + child IDs)
/// and produces an algebraic human-readable walkthrough of principal winning variations.
pub fn compress_and_narrate_proof(
    cert: &ProofCertificate,
    max_lines: usize,
) -> (ProofCertificate, ProofNarrationReport) {
    let nodes_before = cert.dag.nodes.len();
    let node_map: HashMap<u32, &ProofDagNode> = cert.dag.nodes.iter().map(|n| (n.id, n)).collect();

    let mut memo_remap: HashMap<u32, u32> = HashMap::new();
    let mut intern: HashMap<(ProofNodeKind, String, Vec<(u16, u32)>), u32> = HashMap::new();
    let mut new_nodes: Vec<ProofDagNode> = Vec::new();

    fn build_shared(
        old_id: u32,
        board_size: u8,
        map: &HashMap<u32, &ProofDagNode>,
        memo: &mut HashMap<u32, u32>,
        intern: &mut HashMap<(ProofNodeKind, String, Vec<(u16, u32)>), u32>,
        out_nodes: &mut Vec<ProofDagNode>,
    ) -> u32 {
        if let Some(&existing) = memo.get(&old_id) {
            return existing;
        }
        let orig = map[&old_id];
        let mut new_children = Vec::with_capacity(orig.children.len());
        let mut child_sig = Vec::with_capacity(orig.children.len());
        for edge in &orig.children {
            let cid = build_shared(edge.child_id, board_size, map, memo, intern, out_nodes);
            child_sig.push((edge.move_played.to_index(board_size) as u16, cid));
            new_children.push(ProofEdge {
                move_played: edge.move_played,
                child_id: cid,
                threat_category: edge.threat_category,
                opponent_counterwin_checked: edge.opponent_counterwin_checked,
            });
        }
        child_sig.sort_unstable();

        let key = (orig.node_kind, orig.zobrist_hex.clone(), child_sig);
        if let Some(&shared_id) = intern.get(&key) {
            memo.insert(old_id, shared_id);
            return shared_id;
        }

        let new_id = out_nodes.len() as u32;
        out_nodes.push(ProofDagNode {
            id: new_id,
            zobrist_hex: orig.zobrist_hex.clone(),
            to_move: orig.to_move,
            node_kind: orig.node_kind,
            reduction_lemma: orig.reduction_lemma.clone(),
            selected_move: orig.selected_move,
            children: new_children,
            proof_number: orig.proof_number,
            disproof_number: orig.disproof_number,
        });
        intern.insert(key, new_id);
        memo.insert(old_id, new_id);
        new_id
    }

    let new_root = if node_map.contains_key(&cert.dag.root_id) {
        build_shared(
            cert.dag.root_id,
            cert.board_size,
            &node_map,
            &mut memo_remap,
            &mut intern,
            &mut new_nodes,
        )
    } else {
        0
    };

    let mut compressed = cert.clone();
    compressed.dag = ProofDag {
        root_id: new_root,
        nodes: new_nodes,
    };
    compressed = compressed.finalize_hash();

    let vars = extract_proof_variations(&compressed, max_lines.max(1));
    let mut story = Vec::new();
    match &compressed.status {
        ProofStatus::ProvedWin {
            winner,
            depth_bound,
            winning_move,
        } => {
            let mv_str = winning_move
                .map(|m| m.to_algebraic(compressed.board_size))
                .unwrap_or_else(|| "-".to_string());
            story.push(format!(
                "Verified {:?} forced win (depth <= {depth_bound}) starting at {mv_str}.",
                winner
            ));
        }
        ProofStatus::ProvedLoss { loser, depth_bound } => {
            story.push(format!("Verified forced loss for {:?} within {depth_bound} plies.", loser));
        }
        ProofStatus::ProvedDraw => story.push("Verified exact game-theoretic draw.".to_string()),
        ProofStatus::Unresolved { reason, .. } => {
            story.push(format!("Proof search stopped without terminal proof ({reason:?})."));
        }
    }

    for (i, line) in vars.iter().enumerate() {
        let moves_fmt: Vec<String> = line
            .moves
            .iter()
            .map(|(col, _, alg)| format!("{}:{alg}", col.symbol()))
            .collect();
        story.push(format!(
            "Line {}: {} -> {:?}",
            i + 1,
            moves_fmt.join(" -> "),
            line.terminal_kind
        ));
    }

    let nodes_after = compressed.dag.nodes.len();
    let report = ProofNarrationReport {
        certificate_id: compressed.certificate_id.clone(),
        nodes_before_sharing: nodes_before,
        nodes_after_sharing: nodes_after,
        winning_line_count: vars.len(),
        step_by_step_story: story,
    };

    (compressed, report)
}
