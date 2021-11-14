use std::collections::HashMap;
use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Color, Coord, RuleProfile};

use crate::certificate::{ProofCertificate, ProofDag, ProofDagNode, ProofEdge, ProofNodeKind};
use crate::threat::{analyze_threats, is_legal_stone, ThreatCategory};
use crate::vcf::{solve_vcf, VcfLimits};

/// Readable variation extracted from a `ProofCertificate` DAG.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProofVariationLine {
    pub moves: Vec<(Color, Coord, String)>,
    pub terminal_kind: ProofNodeKind,
}

/// Extracts principal and branching variations from a verified proof DAG.
pub fn extract_proof_variations(cert: &ProofCertificate, max_lines: usize) -> Vec<ProofVariationLine> {
    let mut lines = Vec::new();
    let mut path = Vec::new();
    let node_map: HashMap<u32, &ProofDagNode> =
        cert.dag.nodes.iter().map(|n| (n.id, n)).collect();
    collect_variations_rec(
        cert.dag.root_id,
        cert.board_size,
        &node_map,
        &mut path,
        &mut lines,
        max_lines,
    );
    lines
}

fn collect_variations_rec(
    node_id: u32,
    board_size: u8,
    node_map: &HashMap<u32, &ProofDagNode>,
    path: &mut Vec<(Color, Coord, String)>,
    out: &mut Vec<ProofVariationLine>,
    max_lines: usize,
) {
    if out.len() >= max_lines {
        return;
    }
    let Some(&node) = node_map.get(&node_id) else {
        return;
    };
    if node.children.is_empty() {
        out.push(ProofVariationLine {
            moves: path.clone(),
            terminal_kind: node.node_kind,
        });
        return;
    }
    for edge in &node.children {
        path.push((
            node.to_move,
            edge.move_played,
            edge.move_played.to_algebraic(board_size),
        ));
        collect_variations_rec(edge.child_id, board_size, node_map, path, out, max_lines);
        path.pop();
        if out.len() >= max_lines {
            break;
        }
    }
}

/// Compresses a `ProofDag` by removing unreachable nodes and deduplicating nodes that share
/// `(zobrist_hex, to_move, node_kind)`.
pub fn compact_proof_dag(dag: &ProofDag) -> ProofDag {
    let node_map: HashMap<u32, &ProofDagNode> = dag.nodes.iter().map(|n| (n.id, n)).collect();
    let mut old_to_new: HashMap<u32, u32> = HashMap::new();
    let mut zkey_to_new: HashMap<(String, Color, ProofNodeKind), u32> = HashMap::new();
    let mut new_nodes: Vec<ProofDagNode> = Vec::new();

    fn visit(
        old_id: u32,
        node_map: &HashMap<u32, &ProofDagNode>,
        old_to_new: &mut HashMap<u32, u32>,
        zkey_to_new: &mut HashMap<(String, Color, ProofNodeKind), u32>,
        new_nodes: &mut Vec<ProofDagNode>,
    ) -> Option<u32> {
        if let Some(&id) = old_to_new.get(&old_id) {
            return Some(id);
        }
        let node = *node_map.get(&old_id)?;
        let key = (node.zobrist_hex.clone(), node.to_move, node.node_kind);
        if node.children.is_empty() {
            if let Some(&dup_id) = zkey_to_new.get(&key) {
                old_to_new.insert(old_id, dup_id);
                return Some(dup_id);
            }
        }
        let new_id = new_nodes.len() as u32;
        old_to_new.insert(old_id, new_id);
        new_nodes.push(ProofDagNode {
            id: new_id,
            zobrist_hex: node.zobrist_hex.clone(),
            to_move: node.to_move,
            node_kind: node.node_kind,
            reduction_lemma: node.reduction_lemma.clone(),
            selected_move: node.selected_move,
            children: Vec::new(),
            proof_number: node.proof_number,
            disproof_number: node.disproof_number,
        });
        if node.children.is_empty() {
            zkey_to_new.insert(key, new_id);
        }
        let mut new_edges = Vec::with_capacity(node.children.len());
        for e in &node.children {
            if let Some(cid) = visit(e.child_id, node_map, old_to_new, zkey_to_new, new_nodes) {
                new_edges.push(ProofEdge {
                    move_played: e.move_played,
                    child_id: cid,
                    threat_category: e.threat_category,
                    opponent_counterwin_checked: e.opponent_counterwin_checked,
                });
            }
        }
        new_nodes[new_id as usize].children = new_edges;
        Some(new_id)
    }

    let root_id = visit(
        dag.root_id,
        &node_map,
        &mut old_to_new,
        &mut zkey_to_new,
        &mut new_nodes,
    )
    .unwrap_or(0);
    ProofDag {
        root_id,
        nodes: new_nodes,
    }
}

/// Evaluates candidate defensive moves for `defender` by testing whether `attacker` has a bounded
/// VCF refutation after each defense!
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefenseRefutationEntry {
    pub defense: Coord,
    pub algebraic: String,
    pub survives_vcf: bool,
    pub attacker_refutation_move: Option<Coord>,
}

pub fn analyze_defensive_refutations(
    board: &mut Board,
    profile: &RuleProfile,
    defender: Color,
    vcf_depth: usize,
) -> Vec<DefenseRefutationEntry> {
    let n = board.size();
    let attacker = defender.opponent();
    let ta = analyze_threats(board, profile, attacker);
    let mut cands: Vec<Coord> = ta
        .overlapping_defenses
        .iter()
        .filter(|d| d.is_legal_for_defender)
        .map(|d| d.coord)
        .collect();
    for &f in &ta.defender_fours {
        if !cands.contains(&f) {
            cands.push(f);
        }
    }
    if cands.is_empty() {
        for r in 0..n {
            for c in 0..n {
                let coord = Coord::new(r, c);
                if board.get(coord).is_empty() && is_legal_stone(board, profile, defender, coord) {
                    if board.cell_summary(coord, attacker).score >= 25 {
                        cands.push(coord);
                    }
                }
            }
        }
    }
    cands.truncate(14);

    let mut out = Vec::with_capacity(cands.len());
    for def in cands {
        if board.place_stone(def, defender).is_err() {
            continue;
        }
        let wins_immediately = board.is_winning_move(def, defender);
        let (survives, refutation) = if wins_immediately {
            (true, None)
        } else {
            let vcf = solve_vcf(
                "refute-check",
                board,
                profile,
                "normal",
                attacker,
                VcfLimits {
                    max_depth: vcf_depth,
                    max_nodes: 3_000,
                    time_limit_ms: 80,
                },
            );
            match vcf.status {
                crate::certificate::ProofStatus::ProvedWin { winning_move, .. } => {
                    (false, winning_move)
                }
                _ => (true, None),
            }
        };
        let _ = board.remove_stone(def);
        out.push(DefenseRefutationEntry {
            defense: def,
            algebraic: def.to_algebraic(n),
            survives_vcf: survives,
            attacker_refutation_move: refutation,
        });
    }
    let _ = ThreatCategory::ImmediateFive;
    out.sort_by(|a, b| b.survives_vcf.cmp(&a.survives_vcf).then_with(|| a.defense.cmp(&b.defense)));
    out
}
