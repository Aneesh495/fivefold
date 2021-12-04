use std::collections::{HashMap, HashSet};
use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Cell, Color, Coord, RuleProfile, ZOBRIST};

use crate::certificate::{
    ProofCertificate, ProofDag, ProofDagNode, ProofEdge, ProofNodeKind, ProofStatus, RootStone,
    SearchKind, UnresolvedReason,
};
use crate::threat::{
    analyze_threats, compute_forced_replies_after_threat, is_legal_stone, ReductionLemma,
    ThreatCategory, ThreatInstance,
};

/// Resource bounds controlling the iterative dependency threat-tree search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreatTreeLimits {
    pub max_depth: usize,
    pub max_nodes: u64,
    pub include_open_threes: bool,
    pub max_defenses_per_threat: usize,
}

impl Default for ThreatTreeLimits {
    fn default() -> Self {
        Self {
            max_depth: 11,
            max_nodes: 25_000,
            include_open_threes: true,
            max_defenses_per_threat: 10,
        }
    }
}

/// Trace step capturing dependency resolution during threat-tree search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyStepTrace {
    pub depth: usize,
    pub node_id: u32,
    pub attacker_move: Coord,
    pub attacker_algebraic: String,
    pub category: ThreatCategory,
    pub forced_reply_count: usize,
    pub rest_squares_unlocked: usize,
}

/// Combined outcome + machine-readable trace returned by `solve_threat_tree`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreatTreeOutcome {
    pub certificate: ProofCertificate,
    pub trace_steps: Vec<DependencyStepTrace>,
    pub dependency_roots_evaluated: usize,
    pub total_transposition_hits: u64,
}

struct TreeBuilder {
    profile: RuleProfile,
    attacker: Color,
    defender: Color,
    limits: ThreatTreeLimits,
    nodes_explored: u64,
    tt_hits: u64,
    dag_nodes: Vec<ProofDagNode>,
    traces: Vec<DependencyStepTrace>,
    transposition: HashMap<(u64, u8, usize), Option<u32>>,
}

impl TreeBuilder {
    fn alloc_node(
        &mut self,
        board: &Board,
        to_move: Color,
        node_kind: ProofNodeKind,
        lemma: ReductionLemma,
        selected_move: Option<Coord>,
        pn: u32,
        dn: u32,
    ) -> u32 {
        let id = self.dag_nodes.len() as u32;
        let zh = ZOBRIST.hash_board(board, Some(to_move), self.profile.id);
        self.dag_nodes.push(ProofDagNode {
            id,
            zobrist_hex: format!("{:016x}{:016x}", zh.hi, zh.lo),
            to_move,
            node_kind,
            reduction_lemma: lemma,
            selected_move,
            children: Vec::new(),
            proof_number: pn,
            disproof_number: dn,
        });
        id
    }

    fn search_or(&mut self, board: &mut Board, depth: usize, max_depth: usize) -> Option<u32> {
        if self.nodes_explored >= self.limits.max_nodes || depth > max_depth {
            return None;
        }
        self.nodes_explored += 1;

        let key_hash = ZOBRIST.hash_board(board, Some(self.attacker), self.profile.id).lo;
        let rem_depth = max_depth - depth;
        if let Some(cached) = self.transposition.get(&(key_hash, self.attacker.index() as u8, rem_depth)) {
            self.tt_hits += 1;
            return *cached;
        }

        // First guard: check if defender already has an immediate winning five.
        let analysis = analyze_threats(board, &self.profile, self.attacker);
        let opp_has_immediate_five = !analysis.defender_immediate_fives.is_empty();
        let mut ta = analysis.attacker_threats;

        // Filter attacker candidate threats: immediate fives win at once; otherwise any threat
        // must either block/override or defender must have no immediate 5 (unless attacker makes 5).
        if opp_has_immediate_five {
            ta.retain(|t| t.category == ThreatCategory::ImmediateFive);
        } else if !self.limits.include_open_threes {
            ta.retain(|t| t.category.is_four_or_five());
        }

        // Prioritize higher forcing tempo and rest-square unlock chains.
        let prior_unlocked: HashSet<Coord> = ta.iter().flat_map(|t| t.rest_squares.iter().copied()).collect();
        ta.sort_by(|a, b| {
            let a_unlock = usize::from(prior_unlocked.contains(&a.gain_square));
            let b_unlock = usize::from(prior_unlocked.contains(&b.gain_square));
            b.tempo_priority
                .cmp(&a.tempo_priority)
                .then_with(|| b_unlock.cmp(&a_unlock))
                .then_with(|| a.gain_square.cmp(&b.gain_square))
        });

        for threat in ta {
            if self.nodes_explored >= self.limits.max_nodes {
                break;
            }
            if !is_legal_stone(board, &self.profile, self.attacker, threat.gain_square) {
                continue;
            }
            if board.place_stone(threat.gain_square, self.attacker).is_err() {
                continue;
            }

            if board.is_winning_move(threat.gain_square, self.attacker) {
                let term_id = self.alloc_node(
                    board,
                    self.defender,
                    ProofNodeKind::TerminalWin,
                    ReductionLemma::TerminalFiveInARow,
                    None,
                    0,
                    u32::MAX,
                );
                let _ = board.remove_stone(threat.gain_square);
                let or_id = self.alloc_node(
                    board,
                    self.attacker,
                    ProofNodeKind::OrNode,
                    ReductionLemma::TerminalFiveInARow,
                    Some(threat.gain_square),
                    0,
                    u32::MAX,
                );
                self.dag_nodes[or_id as usize].children.push(ProofEdge {
                    move_played: threat.gain_square,
                    child_id: term_id,
                    threat_category: Some(threat.category),
                    opponent_counterwin_checked: true,
                });
                self.traces.push(DependencyStepTrace {
                    depth,
                    node_id: or_id,
                    attacker_move: threat.gain_square,
                    attacker_algebraic: threat.gain_square.to_algebraic(board.size()),
                    category: threat.category,
                    forced_reply_count: 0,
                    rest_squares_unlocked: 0,
                });
                self.transposition.insert((key_hash, self.attacker.index() as u8, rem_depth), Some(or_id));
                return Some(or_id);
            }

            if let Some(and_id) = self.search_and(board, &threat, depth + 1, max_depth) {
                let _ = board.remove_stone(threat.gain_square);
                let or_id = self.alloc_node(
                    board,
                    self.attacker,
                    ProofNodeKind::OrNode,
                    self.dag_nodes[and_id as usize].reduction_lemma.clone(),
                    Some(threat.gain_square),
                    0,
                    u32::MAX,
                );
                self.dag_nodes[or_id as usize].children.push(ProofEdge {
                    move_played: threat.gain_square,
                    child_id: and_id,
                    threat_category: Some(threat.category),
                    opponent_counterwin_checked: true,
                });
                self.traces.push(DependencyStepTrace {
                    depth,
                    node_id: or_id,
                    attacker_move: threat.gain_square,
                    attacker_algebraic: threat.gain_square.to_algebraic(board.size()),
                    category: threat.category,
                    forced_reply_count: self.dag_nodes[and_id as usize].children.len(),
                    rest_squares_unlocked: threat.rest_squares.len(),
                });
                self.transposition.insert((key_hash, self.attacker.index() as u8, rem_depth), Some(or_id));
                return Some(or_id);
            }
            let _ = board.remove_stone(threat.gain_square);
        }

        self.transposition.insert((key_hash, self.attacker.index() as u8, rem_depth), None);
        None
    }

    fn search_and(
        &mut self,
        board: &mut Board,
        attacking_threat: &ThreatInstance,
        depth: usize,
        max_depth: usize,
    ) -> Option<u32> {
        let forced =
            compute_forced_replies_after_threat(board, &self.profile, self.attacker, attacking_threat);
        if forced.defender_has_no_legal_defense {
            let term_id = self.alloc_node(
                board,
                self.defender,
                ProofNodeKind::AndNode,
                forced.lemma.clone(),
                None,
                0,
                u32::MAX,
            );
            return Some(term_id);
        }
        if forced.replies.is_empty()
            || matches!(
                forced.lemma,
                ReductionLemma::HeuristicCutoff | ReductionLemma::FullLegalExhaustive
            )
            || forced.replies.len() > self.limits.max_defenses_per_threat
        {
            return None;
        }
        if depth >= max_depth {
            return None;
        }

        let mut edges = Vec::with_capacity(forced.replies.len());
        for &def_move in &forced.replies {
            if board.place_stone(def_move, self.defender).is_err() {
                return None;
            }
            if board.is_winning_move(def_move, self.defender) {
                let _ = board.remove_stone(def_move);
                return None;
            }
            let child_opt = self.search_or(board, depth + 1, max_depth);
            let _ = board.remove_stone(def_move);
            match child_opt {
                Some(child_id) => edges.push(ProofEdge {
                    move_played: def_move,
                    child_id,
                    threat_category: None,
                    opponent_counterwin_checked: true,
                }),
                None => return None,
            }
        }

        let and_id = self.alloc_node(
            board,
            self.defender,
            ProofNodeKind::AndNode,
            forced.lemma,
            None,
            0,
            u32::MAX,
        );
        self.dag_nodes[and_id as usize].children = edges;
        Some(and_id)
    }
}

/// Runs iterative-deepening Allis dependency-tree search and emits a hashed `ProofCertificate`.
pub fn solve_threat_tree(
    cert_id: &str,
    board: &Board,
    profile: &RuleProfile,
    opening_phase: &str,
    attacker: Color,
    limits: ThreatTreeLimits,
) -> ThreatTreeOutcome {
    let start = std::time::Instant::now();
    let mut root_board = board.clone();
    let root_analysis = analyze_threats(&mut root_board, profile, attacker);
    let dependency_roots = root_analysis.dependencies.len();

    let mut total_nodes = 0u64;
    let mut total_tt_hits = 0u64;
    let mut final_traces = Vec::new();

    for d in (1..=limits.max_depth).step_by(2) {
        let mut work = board.clone();
        let mut builder = TreeBuilder {
            profile: profile.clone(),
            attacker,
            defender: attacker.opponent(),
            limits,
            nodes_explored: 0,
            tt_hits: 0,
            dag_nodes: Vec::new(),
            traces: Vec::new(),
            transposition: HashMap::new(),
        };
        let found = builder.search_or(&mut work, 0, d);
        total_nodes += builder.nodes_explored;
        total_tt_hits += builder.tt_hits;
        if let Some(root_id) = found {
            final_traces = builder.traces;
            final_traces.reverse();
            let winning_move = builder.dag_nodes[root_id as usize].selected_move;
            let zh = ZOBRIST.hash_board(board, Some(attacker), profile.id);
            let cert = ProofCertificate {
                schema_version: "1.0.0".to_string(),
                certificate_id: cert_id.to_string(),
                profile_slug: profile.slug.clone(),
                profile_version: profile.version.clone(),
                opening_phase: opening_phase.to_string(),
                board_size: board.size(),
                root_zobrist_hex: format!("{:016x}{:016x}", zh.hi, zh.lo),
                root_stones: collect_root_stones(board),
                root_actions: Vec::new(),
                attacker,
                to_move: attacker,
                search_kind: if limits.include_open_threes {
                    SearchKind::Vct
                } else {
                    SearchKind::Vcf
                },
                status: ProofStatus::ProvedWin {
                    winner: attacker,
                    depth_bound: d,
                    winning_move,
                },
                dag: ProofDag {
                    root_id,
                    nodes: builder.dag_nodes,
                },
                nodes_explored: total_nodes,
                elapsed_ms: start.elapsed().as_millis() as u64,
                sha256_digest: String::new(),
            }
            .finalize_hash();
            return ThreatTreeOutcome {
                certificate: cert,
                trace_steps: final_traces,
                dependency_roots_evaluated: dependency_roots,
                total_transposition_hits: total_tt_hits,
            };
        }
        if total_nodes >= limits.max_nodes {
            break;
        }
    }

    let zh = ZOBRIST.hash_board(board, Some(attacker), profile.id);
    let cert = ProofCertificate {
        schema_version: "1.0.0".to_string(),
        certificate_id: cert_id.to_string(),
        profile_slug: profile.slug.clone(),
        profile_version: profile.version.clone(),
        opening_phase: opening_phase.to_string(),
        board_size: board.size(),
        root_zobrist_hex: format!("{:016x}{:016x}", zh.hi, zh.lo),
        root_stones: collect_root_stones(board),
        root_actions: Vec::new(),
        attacker,
        to_move: attacker,
        search_kind: if limits.include_open_threes {
            SearchKind::Vct
        } else {
            SearchKind::Vcf
        },
        status: ProofStatus::Unresolved {
            reason: if total_nodes >= limits.max_nodes {
                UnresolvedReason::NodeBudgetExhausted
            } else {
                UnresolvedReason::DepthLimitReached
            },
            nodes_explored: total_nodes,
            best_heuristic_move: root_analysis
                .attacker_threats
                .first()
                .map(|t| t.gain_square),
        },
        dag: ProofDag {
            root_id: 0,
            nodes: vec![ProofDagNode {
                id: 0,
                zobrist_hex: format!("{:016x}{:016x}", zh.hi, zh.lo),
                to_move: attacker,
                node_kind: ProofNodeKind::OrNode,
                reduction_lemma: ReductionLemma::HeuristicCutoff,
                selected_move: None,
                children: Vec::new(),
                proof_number: 1,
                disproof_number: 1,
            }],
        },
        nodes_explored: total_nodes,
        elapsed_ms: start.elapsed().as_millis() as u64,
        sha256_digest: String::new(),
    }
    .finalize_hash();

    ThreatTreeOutcome {
        certificate: cert,
        trace_steps: final_traces,
        dependency_roots_evaluated: dependency_roots,
        total_transposition_hits: total_tt_hits,
    }
}

fn collect_root_stones(board: &Board) -> Vec<RootStone> {
    let mut out = Vec::new();
    let n = board.size();
    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if let Cell::Stone(color) = board.get(coord) {
                out.push(RootStone { coord, color });
            }
        }
    }
    out
}
