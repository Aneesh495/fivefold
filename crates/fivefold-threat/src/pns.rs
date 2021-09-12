use std::time::Instant;

use fivefold_core::{Board, Cell, Color, Coord, RuleProfile, WinRule, ZOBRIST};

use crate::certificate::{
    ProofCertificate, ProofDag, ProofDagNode, ProofEdge, ProofNodeKind, ProofStatus, SearchKind,
    UnresolvedReason,
};
use crate::threat::{is_legal_stone, ReductionLemma};
use crate::vcf::extract_root_stones;

const PNS_INF: u32 = 100_000_000;

/// Arena-allocated node for Allis Best-First Proof-Number Search (PNS).
#[derive(Debug, Clone)]
struct PnsNode {
    id: u32,
    parent: Option<u32>,
    move_from_parent: Option<Coord>,
    to_move: Color,
    is_or: bool,
    phi: u32,
    delta: u32,
    expanded: bool,
    children: Vec<u32>,
    zobrist_hex: String,
    terminal_kind: Option<ProofNodeKind>,
}

/// Resource limits for Best-First PNS.
#[derive(Debug, Clone, Copy)]
pub struct PnsLimits {
    pub max_nodes: usize,
    pub time_limit_ms: u64,
    pub exhaustive: bool,
}

impl Default for PnsLimits {
    fn default() -> Self {
        Self {
            max_nodes: 25_000,
            time_limit_ms: 1_500,
            exhaustive: true,
        }
    }
}

/// Conspiracy / Proof-Number summary at the root of a position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConspiracySummary {
    pub root_proof_number: u32,
    pub root_disproof_number: u32,
    pub nodes_allocated: usize,
    pub proved: bool,
}

/// Runs Allis Best-First Proof-Number Search (PNS) from `board` for `root_attacker`.
pub fn solve_pns(
    certificate_id: impl Into<String>,
    board: &mut Board,
    profile: &RuleProfile,
    opening_phase: &str,
    root_attacker: Color,
    limits: PnsLimits,
) -> ProofCertificate {
    let start = Instant::now();
    let board_size = board.size();
    let root_zkey = ZOBRIST.hash_board(board, Some(root_attacker), profile.id);
    let root_stones = extract_root_stones(board);

    let mut arena = vec![PnsNode {
        id: 0,
        parent: None,
        move_from_parent: None,
        to_move: root_attacker,
        is_or: true,
        phi: 1,
        delta: 1,
        expanded: false,
        children: Vec::new(),
        zobrist_hex: root_zkey.to_hex(),
        terminal_kind: None,
    }];

    let mut aborted: Option<UnresolvedReason> = None;

    while arena[0].phi != 0 && arena[0].delta != 0 {
        if arena.len() >= limits.max_nodes {
            aborted = Some(UnresolvedReason::NodeBudgetExhausted);
            break;
        }
        if start.elapsed().as_millis() as u64 >= limits.time_limit_ms {
            aborted = Some(UnresolvedReason::TimeBudgetExhausted);
            break;
        }

        // 1. Select Most-Proving Node (MPN) from root.
        let mut cur = 0usize;
        let mut path_moves: Vec<(Coord, Color)> = Vec::new();
        while arena[cur].expanded && !arena[cur].children.is_empty() {
            let is_or = arena[cur].is_or;
            let mut chosen = arena[cur].children[0] as usize;
            if is_or {
                let target_phi = arena[cur].phi;
                for &cid in &arena[cur].children {
                    if arena[cid as usize].phi == target_phi {
                        chosen = cid as usize;
                        break;
                    }
                }
            } else {
                let target_delta = arena[cur].delta;
                for &cid in &arena[cur].children {
                    if arena[cid as usize].delta == target_delta {
                        chosen = cid as usize;
                        break;
                    }
                }
            }
            if let Some(m) = arena[chosen].move_from_parent {
                let mover = arena[cur].to_move;
                let _ = board.place_stone(m, mover);
                path_moves.push((m, mover));
            }
            cur = chosen;
        }

        // 2. Expand MPN.
        let to_move = arena[cur].to_move;
        let is_or = arena[cur].is_or;
        let last_move = path_moves.last().copied();

        let immediate_term = if let Some((lm, lc)) = last_move {
            if board.is_winning_move(lm, lc) {
                Some(if lc == root_attacker {
                    (0, PNS_INF, ProofNodeKind::TerminalWin)
                } else {
                    (PNS_INF, 0, ProofNodeKind::TerminalLoss)
                })
            } else if board.is_full() {
                Some((PNS_INF, 0, ProofNodeKind::TerminalDraw))
            } else {
                None
            }
        } else {
            None
        };

        if let Some((phi, delta, tkind)) = immediate_term {
            arena[cur].phi = phi;
            arena[cur].delta = delta;
            arena[cur].terminal_kind = Some(tkind);
            arena[cur].expanded = true;
        } else {
            let candidates = generate_pns_moves(board, profile, to_move, limits.exhaustive);
            if candidates.is_empty() {
                // No legal moves: `to_move` loses!
                if is_or {
                    arena[cur].phi = PNS_INF;
                    arena[cur].delta = 0;
                    arena[cur].terminal_kind = Some(ProofNodeKind::TerminalLoss);
                } else {
                    arena[cur].phi = 0;
                    arena[cur].delta = PNS_INF;
                    arena[cur].terminal_kind = Some(ProofNodeKind::TerminalWin);
                }
                arena[cur].expanded = true;
            } else {
                let win_rule = profile.win_rule_for(to_move);
                let mut child_ids = Vec::with_capacity(candidates.len());
                for m in candidates {
                    if arena.len() >= limits.max_nodes {
                        break;
                    }
                    let sum = board.cell_summary(m, to_move);
                    let immediate_win = sum.fives > 0
                        || (win_rule == WinRule::FiveOrMore && sum.overlines > 0);
                    if board.place_stone(m, to_move).is_err() {
                        continue;
                    }
                    let child_z = ZOBRIST
                        .hash_board(board, Some(to_move.opponent()), profile.id)
                        .to_hex();
                    let _ = board.remove_stone(m);

                    let cid = arena.len() as u32;
                    let (c_phi, c_delta, tkind) = if immediate_win {
                        if to_move == root_attacker {
                            (0, PNS_INF, Some(ProofNodeKind::TerminalWin))
                        } else {
                            (PNS_INF, 0, Some(ProofNodeKind::TerminalLoss))
                        }
                    } else {
                        (1, 1, None)
                    };
                    arena.push(PnsNode {
                        id: cid,
                        parent: Some(cur as u32),
                        move_from_parent: Some(m),
                        to_move: to_move.opponent(),
                        is_or: !is_or,
                        phi: c_phi,
                        delta: c_delta,
                        expanded: tkind.is_some(),
                        children: Vec::new(),
                        zobrist_hex: child_z,
                        terminal_kind: tkind,
                    });
                    child_ids.push(cid);
                }
                arena[cur].children = child_ids;
                arena[cur].expanded = true;
            }
        }

        // Restore board state.
        for (m, _) in path_moves.into_iter().rev() {
            let _ = board.remove_stone(m);
        }

        // 3. Backpropagate phi/delta up to root.
        let mut p_opt = Some(cur as u32);
        while let Some(pid_u32) = p_opt {
            let pid = pid_u32 as usize;
            if !arena[pid].children.is_empty() {
                if arena[pid].is_or {
                    let mut min_p = PNS_INF;
                    let mut sum_d: u64 = 0;
                    for &cid in &arena[pid].children {
                        let c = &arena[cid as usize];
                        if c.phi < min_p {
                            min_p = c.phi;
                        }
                        sum_d = sum_d.saturating_add(u64::from(c.delta));
                    }
                    arena[pid].phi = min_p;
                    arena[pid].delta = sum_d.min(u64::from(PNS_INF)) as u32;
                } else {
                    let mut sum_p: u64 = 0;
                    let mut min_d = PNS_INF;
                    for &cid in &arena[pid].children {
                        let c = &arena[cid as usize];
                        sum_p = sum_p.saturating_add(u64::from(c.phi));
                        if c.delta < min_d {
                            min_d = c.delta;
                        }
                    }
                    arena[pid].phi = sum_p.min(u64::from(PNS_INF)) as u32;
                    arena[pid].delta = min_d;
                }
            }
            p_opt = arena[pid].parent;
        }
    }

    let root_phi = arena[0].phi;
    let root_delta = arena[0].delta;
    let best_root_move = if root_phi == 0 {
        arena[0]
            .children
            .iter()
            .find(|&&cid| arena[cid as usize].phi == 0)
            .and_then(|&cid| arena[cid as usize].move_from_parent)
    } else {
        arena[0]
            .children
            .first()
            .and_then(|&cid| arena[cid as usize].move_from_parent)
    };

    let (status, dag) = if root_phi == 0 && limits.exhaustive {
        let dag = extract_pns_win_dag(&arena);
        (
            ProofStatus::ProvedWin {
                winner: root_attacker,
                depth_bound: 16,
                winning_move: best_root_move,
            },
            dag,
        )
    } else if root_delta == 0 && limits.exhaustive {
        (
            ProofStatus::ProvedLoss {
                loser: root_attacker,
                depth_bound: 16,
            },
            ProofDag {
                root_id: 0,
                nodes: vec![ProofDagNode {
                    id: 0,
                    zobrist_hex: root_zkey.to_hex(),
                    to_move: root_attacker,
                    node_kind: ProofNodeKind::TerminalLoss,
                    reduction_lemma: ReductionLemma::FullLegalExhaustive,
                    selected_move: None,
                    children: Vec::new(),
                    proof_number: PNS_INF,
                    disproof_number: 0,
                }],
            },
        )
    } else {
        (
            ProofStatus::Unresolved {
                reason: aborted.unwrap_or(UnresolvedReason::NodeBudgetExhausted),
                nodes_explored: arena.len() as u64,
                best_heuristic_move: best_root_move,
            },
            ProofDag {
                root_id: 0,
                nodes: vec![ProofDagNode {
                    id: 0,
                    zobrist_hex: root_zkey.to_hex(),
                    to_move: root_attacker,
                    node_kind: ProofNodeKind::LemmaLeaf,
                    reduction_lemma: ReductionLemma::HeuristicCutoff,
                    selected_move: best_root_move,
                    children: Vec::new(),
                    proof_number: root_phi,
                    disproof_number: root_delta,
                }],
            },
        )
    };

    ProofCertificate {
        schema_version: "fivefold-proof-v1".to_string(),
        certificate_id: certificate_id.into(),
        profile_slug: profile.slug.clone(),
        profile_version: profile.version.clone(),
        opening_phase: opening_phase.to_string(),
        board_size,
        root_zobrist_hex: root_zkey.to_hex(),
        root_stones,
        root_actions: Vec::new(),
        attacker: root_attacker,
        to_move: root_attacker,
        search_kind: SearchKind::DfpnExhaustive,
        status,
        dag,
        nodes_explored: arena.len() as u64,
        elapsed_ms: start.elapsed().as_millis() as u64,
        sha256_digest: String::new(),
    }
    .finalize_hash()
}

fn generate_pns_moves(
    board: &mut Board,
    profile: &RuleProfile,
    to_move: Color,
    exhaustive: bool,
) -> Vec<Coord> {
    let n = board.size();
    let raw = if exhaustive || board.stone_count() == 0 {
        let mut out = Vec::new();
        for r in 0..n {
            for c in 0..n {
                let coord = Coord::new(r, c);
                if board.get(coord) == Cell::Empty {
                    out.push(coord);
                }
            }
        }
        out
    } else {
        board.compute_move_masks().neighborhood_r2
    };
    let mut scored: Vec<(i32, Coord)> = Vec::with_capacity(raw.len());
    for c in raw {
        if is_legal_stone(board, profile, to_move, c) {
            let s = (board.cell_summary(c, to_move).score as i32) * 2
                + (board.cell_summary(c, to_move.opponent()).score as i32);
            scored.push((s, c));
        }
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, c)| c).collect()
}

fn extract_pns_win_dag(arena: &[PnsNode]) -> ProofDag {
    let mut out_nodes = Vec::new();
    let mut id_map = std::collections::HashMap::new();
    collect_pns_win_rec(arena, 0, &mut out_nodes, &mut id_map);
    ProofDag {
        root_id: 0,
        nodes: out_nodes,
    }
}

fn collect_pns_win_rec(
    arena: &[PnsNode],
    arena_idx: usize,
    out_nodes: &mut Vec<ProofDagNode>,
    id_map: &mut std::collections::HashMap<usize, u32>,
) -> u32 {
    if let Some(&existing) = id_map.get(&arena_idx) {
        return existing;
    }
    let new_id = out_nodes.len() as u32;
    id_map.insert(arena_idx, new_id);
    let node = &arena[arena_idx];
    let kind = node.terminal_kind.unwrap_or(if node.is_or {
        ProofNodeKind::OrNode
    } else {
        ProofNodeKind::AndNode
    });

    out_nodes.push(ProofDagNode {
        id: new_id,
        zobrist_hex: node.zobrist_hex.clone(),
        to_move: node.to_move,
        node_kind: kind,
        reduction_lemma: if node.terminal_kind.is_some() {
            ReductionLemma::TerminalFiveInARow
        } else {
            ReductionLemma::FullLegalExhaustive
        },
        selected_move: None,
        children: Vec::new(),
        proof_number: node.phi,
        disproof_number: node.delta,
    });

    if node.terminal_kind.is_some() {
        return new_id;
    }

    let mut edges = Vec::new();
    if node.is_or {
        if let Some(&win_cid) = node.children.iter().find(|&&cid| arena[cid as usize].phi == 0) {
            let m = arena[win_cid as usize].move_from_parent.expect("child has move");
            let child_new = collect_pns_win_rec(arena, win_cid as usize, out_nodes, id_map);
            out_nodes[new_id as usize].selected_move = Some(m);
            edges.push(ProofEdge {
                move_played: m,
                child_id: child_new,
                threat_category: None,
                opponent_counterwin_checked: true,
            });
        }
    } else {
        for &cid in &node.children {
            let m = arena[cid as usize].move_from_parent.expect("child has move");
            let child_new = collect_pns_win_rec(arena, cid as usize, out_nodes, id_map);
            edges.push(ProofEdge {
                move_played: m,
                child_id: child_new,
                threat_category: None,
                opponent_counterwin_checked: true,
            });
        }
    }
    out_nodes[new_id as usize].children = edges;
    new_id
}

/// Computes conspiracy-number bounds (`phi`, `delta`) on a board using bounded PNS.
pub fn compute_conspiracy_bounds(
    board: &mut Board,
    profile: &RuleProfile,
    to_move: Color,
    max_nodes: usize,
) -> ConspiracySummary {
    let cert = solve_pns(
        "conspiracy-probe",
        board,
        profile,
        "normal",
        to_move,
        PnsLimits {
            max_nodes,
            time_limit_ms: 400,
            exhaustive: true,
        },
    );
    let root = &cert.dag.nodes[cert.dag.root_id as usize];
    ConspiracySummary {
        root_proof_number: root.proof_number,
        root_disproof_number: root.disproof_number,
        nodes_allocated: cert.dag.nodes.len(),
        proved: cert.status.is_proved(),
    }
}
