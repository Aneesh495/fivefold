use std::collections::HashMap;
use std::time::Instant;

use fivefold_core::{Board, Color, Coord, RuleProfile, ZOBRIST};

use crate::certificate::{
    ProofCertificate, ProofDag, ProofDagNode, ProofEdge, ProofNodeKind, ProofStatus, SearchKind,
    UnresolvedReason,
};
use crate::threat::{
    analyze_threats, compute_forced_replies_after_threat, is_legal_stone, ReductionLemma,
    ThreatCategory,
};
use crate::vcf::{extract_root_stones, solve_vcf, VcfLimits};

/// Resource limits for VCT (Victory by Continuous Threats) search.
#[derive(Debug, Clone, Copy)]
pub struct VctLimits {
    pub max_depth: usize,
    pub max_nodes: u64,
    pub time_limit_ms: u64,
    pub vcf_leaf_depth: usize,
}

impl Default for VctLimits {
    fn default() -> Self {
        Self {
            max_depth: 10,
            max_nodes: 80_000,
            time_limit_ms: 2_500,
            vcf_leaf_depth: 12,
        }
    }
}

struct VctContext<'a> {
    board: &'a mut Board,
    profile: &'a RuleProfile,
    attacker: Color,
    limits: VctLimits,
    start: Instant,
    nodes_explored: u64,
    aborted: Option<UnresolvedReason>,
    failed_cache: HashMap<(u64, u64, usize), ()>,
    dag_nodes: Vec<ProofDagNode>,
    dag_index: HashMap<(u64, u64, Color), u32>,
}

impl<'a> VctContext<'a> {
    fn check_limits(&mut self) -> bool {
        if self.aborted.is_some() {
            return false;
        }
        if self.nodes_explored >= self.limits.max_nodes {
            self.aborted = Some(UnresolvedReason::NodeBudgetExhausted);
            return false;
        }
        if self.nodes_explored % 128 == 0
            && self.start.elapsed().as_millis() as u64 >= self.limits.time_limit_ms
        {
            self.aborted = Some(UnresolvedReason::TimeBudgetExhausted);
            return false;
        }
        true
    }

    fn alloc_terminal_win(&mut self, to_move: Color, lemma: ReductionLemma) -> u32 {
        let key = ZOBRIST.hash_board(self.board, Some(to_move), self.profile.id);
        let id = self.dag_nodes.len() as u32;
        self.dag_nodes.push(ProofDagNode {
            id,
            zobrist_hex: key.to_hex(),
            to_move,
            node_kind: ProofNodeKind::TerminalWin,
            reduction_lemma: lemma,
            selected_move: None,
            children: Vec::new(),
            proof_number: 0,
            disproof_number: u32::MAX,
        });
        id
    }

    fn import_vcf_subdag(&mut self, cert: &ProofCertificate) -> Option<u32> {
        if !cert.status.is_proved() || cert.dag.nodes.is_empty() {
            return None;
        }
        let base = self.dag_nodes.len() as u32;
        for node in &cert.dag.nodes {
            let shifted_children = node
                .children
                .iter()
                .map(|e| ProofEdge {
                    move_played: e.move_played,
                    child_id: base + e.child_id,
                    threat_category: e.threat_category,
                    opponent_counterwin_checked: e.opponent_counterwin_checked,
                })
                .collect();
            self.dag_nodes.push(ProofDagNode {
                id: base + node.id,
                zobrist_hex: node.zobrist_hex.clone(),
                to_move: node.to_move,
                node_kind: node.node_kind,
                reduction_lemma: node.reduction_lemma.clone(),
                selected_move: node.selected_move,
                children: shifted_children,
                proof_number: node.proof_number,
                disproof_number: node.disproof_number,
            });
        }
        Some(base + cert.dag.root_id)
    }

    fn prove_or(&mut self, rem_depth: usize) -> Option<(u32, Coord)> {
        if !self.check_limits() {
            return None;
        }
        self.nodes_explored += 1;

        let zkey = ZOBRIST.hash_board(self.board, Some(self.attacker), self.profile.id);
        if let Some(&existing_id) = self.dag_index.get(&(zkey.hi, zkey.lo, self.attacker)) {
            if let Some(m) = self.dag_nodes[existing_id as usize].selected_move {
                return Some((existing_id, m));
            }
        }
        if self.failed_cache.contains_key(&(zkey.hi, zkey.lo, rem_depth)) {
            return None;
        }

        // Fast VCF check at every VCT node!
        let vcf_cert = solve_vcf(
            "vct-vcf-leaf",
            self.board,
            self.profile,
            "normal",
            self.attacker,
            VcfLimits {
                max_depth: self.limits.vcf_leaf_depth,
                max_nodes: 4_000,
                time_limit_ms: 80,
            },
        );
        self.nodes_explored += vcf_cert.nodes_explored;
        if let ProofStatus::ProvedWin {
            winning_move: Some(m),
            ..
        } = &vcf_cert.status
        {
            if let Some(sub_root) = self.import_vcf_subdag(&vcf_cert) {
                self.dag_index.insert((zkey.hi, zkey.lo, self.attacker), sub_root);
                return Some((sub_root, *m));
            }
        }

        if rem_depth == 0 {
            self.failed_cache.insert((zkey.hi, zkey.lo, rem_depth), ());
            return None;
        }

        let analysis = analyze_threats(self.board, self.profile, self.attacker);
        let opp_fives = analysis.defender_immediate_fives;
        if opp_fives.len() >= 2 {
            self.failed_cache.insert((zkey.hi, zkey.lo, rem_depth), ());
            return None;
        }
        let opp_fours = analysis.defender_fours;

        // If defender already has an immediate 5, attacker MUST block it with a threat move!
        // If defender has an immediate 4/DoubleThree threat? In VCT, ClosedFour beats OpenThree,
        // so attacker can only ignore defender's OpenThree by playing a Four (not another OpenThree).
        for threat in analysis.attacker_threats {
            let m = threat.gain_square;
            if !opp_fives.is_empty() && opp_fives[0] != m {
                continue;
            }
            if !opp_fours.is_empty() && !threat.category.is_four_or_five() && !opp_fours.contains(&m) {
                // Playing a mere 3 while opponent already threatens a 4 allows opponent to play
                // their 4 (or StraightFour) first unless `m` itself blocks/beats tempo.
                if matches!(threat.category, ThreatCategory::OpenThree | ThreatCategory::DoubleThree) {
                    continue;
                }
            }

            if self.board.place_stone(m, self.attacker).is_err() {
                continue;
            }
            let replies = compute_forced_replies_after_threat(
                self.board,
                self.profile,
                self.attacker,
                &threat,
            );

            if replies.defender_has_no_legal_defense {
                let term_id = self.alloc_terminal_win(
                    self.attacker.opponent(),
                    replies.lemma.clone(),
                );
                let _ = self.board.remove_stone(m);

                let id = self.dag_nodes.len() as u32;
                self.dag_nodes.push(ProofDagNode {
                    id,
                    zobrist_hex: zkey.to_hex(),
                    to_move: self.attacker,
                    node_kind: ProofNodeKind::OrNode,
                    reduction_lemma: replies.lemma,
                    selected_move: Some(m),
                    children: vec![ProofEdge {
                        move_played: m,
                        child_id: term_id,
                        threat_category: Some(threat.category),
                        opponent_counterwin_checked: true,
                    }],
                    proof_number: 0,
                    disproof_number: u32::MAX,
                });
                self.dag_index.insert((zkey.hi, zkey.lo, self.attacker), id);
                return Some((id, m));
            }

            let and_zkey =
                ZOBRIST.hash_board(self.board, Some(self.attacker.opponent()), self.profile.id);
            let mut and_edges = Vec::new();
            let mut all_refuted = true;

            for &def_move in &replies.replies {
                if !is_legal_stone(self.board, self.profile, self.attacker.opponent(), def_move) {
                    continue;
                }
                if self.board.place_stone(def_move, self.attacker.opponent()).is_err() {
                    all_refuted = false;
                    break;
                }
                let def_won = self
                    .board
                    .is_winning_move(def_move, self.attacker.opponent());
                let child_res = if def_won {
                    None
                } else {
                    self.prove_or(rem_depth - 1)
                };
                let _ = self.board.remove_stone(def_move);

                match child_res {
                    Some((child_id, _)) => {
                        and_edges.push(ProofEdge {
                            move_played: def_move,
                            child_id,
                            threat_category: None,
                            opponent_counterwin_checked: true,
                        });
                    }
                    None => {
                        all_refuted = false;
                        break;
                    }
                }
            }

            let _ = self.board.remove_stone(m);

            if all_refuted && !and_edges.is_empty() {
                let and_id = self.dag_nodes.len() as u32;
                self.dag_nodes.push(ProofDagNode {
                    id: and_id,
                    zobrist_hex: and_zkey.to_hex(),
                    to_move: self.attacker.opponent(),
                    node_kind: ProofNodeKind::AndNode,
                    reduction_lemma: replies.lemma.clone(),
                    selected_move: None,
                    children: and_edges,
                    proof_number: 0,
                    disproof_number: u32::MAX,
                });
                let or_id = self.dag_nodes.len() as u32;
                self.dag_nodes.push(ProofDagNode {
                    id: or_id,
                    zobrist_hex: zkey.to_hex(),
                    to_move: self.attacker,
                    node_kind: ProofNodeKind::OrNode,
                    reduction_lemma: replies.lemma,
                    selected_move: Some(m),
                    children: vec![ProofEdge {
                        move_played: m,
                        child_id: and_id,
                        threat_category: Some(threat.category),
                        opponent_counterwin_checked: true,
                    }],
                    proof_number: 0,
                    disproof_number: u32::MAX,
                });
                self.dag_index.insert((zkey.hi, zkey.lo, self.attacker), or_id);
                return Some((or_id, m));
            }
        }

        if self.aborted.is_none() {
            self.failed_cache.insert((zkey.hi, zkey.lo, rem_depth), ());
        }
        None
    }
}

/// Runs iterative-deepening VCT (Victory by Continuous Threats) for `attacker` on `board`.
pub fn solve_vct(
    certificate_id: impl Into<String>,
    board: &mut Board,
    profile: &RuleProfile,
    opening_phase: &str,
    attacker: Color,
    limits: VctLimits,
) -> ProofCertificate {
    let start = Instant::now();
    let board_size = board.size();
    let root_zkey = ZOBRIST.hash_board(board, Some(attacker), profile.id);
    let root_stones = extract_root_stones(board);

    let mut total_nodes = 0u64;
    let mut final_aborted = None;

    for depth in 1..=limits.max_depth {
        let remaining_nodes = limits.max_nodes.saturating_sub(total_nodes);
        let elapsed = start.elapsed().as_millis() as u64;
        if remaining_nodes == 0 || elapsed >= limits.time_limit_ms {
            final_aborted = Some(if remaining_nodes == 0 {
                UnresolvedReason::NodeBudgetExhausted
            } else {
                UnresolvedReason::TimeBudgetExhausted
            });
            break;
        }
        let mut ctx = VctContext {
            board,
            profile,
            attacker,
            limits: VctLimits {
                max_depth: depth,
                max_nodes: remaining_nodes,
                time_limit_ms: limits.time_limit_ms.saturating_sub(elapsed).max(1),
                vcf_leaf_depth: limits.vcf_leaf_depth,
            },
            start: Instant::now(),
            nodes_explored: 0,
            aborted: None,
            failed_cache: HashMap::new(),
            dag_nodes: Vec::new(),
            dag_index: HashMap::new(),
        };

        let found = ctx.prove_or(depth);
        total_nodes += ctx.nodes_explored;
        let aborted = ctx.aborted;

        if let Some((root_id, winning_move)) = found {
            return ProofCertificate {
                schema_version: "fivefold-proof-v1".to_string(),
                certificate_id: certificate_id.into(),
                profile_slug: profile.slug.clone(),
                profile_version: profile.version.clone(),
                opening_phase: opening_phase.to_string(),
                board_size,
                root_zobrist_hex: root_zkey.to_hex(),
                root_stones,
                root_actions: Vec::new(),
                attacker,
                to_move: attacker,
                search_kind: SearchKind::Vct,
                status: ProofStatus::ProvedWin {
                    winner: attacker,
                    depth_bound: depth,
                    winning_move: Some(winning_move),
                },
                dag: ProofDag {
                    root_id,
                    nodes: ctx.dag_nodes,
                },
                nodes_explored: total_nodes,
                elapsed_ms: start.elapsed().as_millis() as u64,
                sha256_digest: String::new(),
            }
            .finalize_hash();
        }
        if aborted.is_some() {
            final_aborted = aborted;
            break;
        }
    }

    let reason = final_aborted.unwrap_or(UnresolvedReason::ThreatSpaceExhausted);
    let root_node = ProofDagNode {
        id: 0,
        zobrist_hex: root_zkey.to_hex(),
        to_move: attacker,
        node_kind: ProofNodeKind::LemmaLeaf,
        reduction_lemma: ReductionLemma::HeuristicCutoff,
        selected_move: None,
        children: Vec::new(),
        proof_number: 1,
        disproof_number: 1,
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
        attacker,
        to_move: attacker,
        search_kind: SearchKind::Vct,
        status: ProofStatus::Unresolved {
            reason,
            nodes_explored: total_nodes,
            best_heuristic_move: None,
        },
        dag: ProofDag {
            root_id: 0,
            nodes: vec![root_node],
        },
        nodes_explored: total_nodes,
        elapsed_ms: start.elapsed().as_millis() as u64,
        sha256_digest: String::new(),
    }
    .finalize_hash()
}
