use std::collections::HashMap;
use std::time::Instant;

use fivefold_core::{Board, Cell, Color, Coord, RuleProfile, ZOBRIST};

use crate::certificate::{
    ProofCertificate, ProofDag, ProofDagNode, ProofEdge, ProofNodeKind, ProofStatus, SearchKind,
    UnresolvedReason,
};
use crate::threat::{is_legal_stone, ReductionLemma};
use crate::vcf::extract_root_stones;

const INF: u32 = 100_000_000;

/// Configuration for Depth-First Proof-Number Search (df-pn).
#[derive(Debug, Clone, Copy)]
pub struct DfpnLimits {
    pub max_nodes: u64,
    pub time_limit_ms: u64,
    pub max_ply: usize,
    /// When true, generates all legal moves at every node (exact exhaustive proof on bounded
    /// boards like 5x5 or 7x7 endgames). When false, restricts branching to tactical neighborhood
    /// candidates after checking immediate threats.
    pub exhaustive_legal_moves: bool,
}

impl Default for DfpnLimits {
    fn default() -> Self {
        Self {
            max_nodes: 200_000,
            time_limit_ms: 4_000,
            max_ply: 30,
            exhaustive_legal_moves: true,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct TtEntry {
    phi: u32,
    delta: u32,
    best_move: Option<Coord>,
}

struct DfpnEngine<'a> {
    board: &'a mut Board,
    profile: &'a RuleProfile,
    root_attacker: Color,
    limits: DfpnLimits,
    start: Instant,
    nodes_explored: u64,
    aborted: Option<UnresolvedReason>,
    tt: HashMap<(u64, u64, Color), TtEntry>,
}

impl<'a> DfpnEngine<'a> {
    fn check_budget(&mut self) -> bool {
        if self.aborted.is_some() {
            return false;
        }
        if self.nodes_explored >= self.limits.max_nodes {
            self.aborted = Some(UnresolvedReason::NodeBudgetExhausted);
            return false;
        }
        if self.nodes_explored % 256 == 0
            && self.start.elapsed().as_millis() as u64 >= self.limits.time_limit_ms
        {
            self.aborted = Some(UnresolvedReason::TimeBudgetExhausted);
            return false;
        }
        true
    }

    #[inline]
    fn lookup_tt_key(&self, k: fivefold_core::ZobristKey, to_move: Color) -> TtEntry {
        self.tt
            .get(&(k.hi, k.lo, to_move))
            .copied()
            .unwrap_or(TtEntry {
                phi: 1,
                delta: 1,
                best_move: None,
            })
    }

    #[inline]
    fn lookup_tt(&self, to_move: Color) -> TtEntry {
        let k = ZOBRIST.hash_board(self.board, Some(to_move), self.profile.id);
        self.lookup_tt_key(k, to_move)
    }

    #[inline]
    fn store_tt(&mut self, to_move: Color, entry: TtEntry) {
        let k = ZOBRIST.hash_board(self.board, Some(to_move), self.profile.id);
        self.tt.insert((k.hi, k.lo, to_move), entry);
    }

    /// Computes child ZobristKey in O(1) without mutating `self.board`.
    #[inline]
    fn child_zobrist(
        &self,
        parent_key: fivefold_core::ZobristKey,
        m: Coord,
        to_move: Color,
    ) -> fivefold_core::ZobristKey {
        let n = self.board.size();
        parent_key
            .xor(ZOBRIST.stone_key(m, n, to_move))
            .xor(ZOBRIST.turn_flip_key())
    }

    fn generate_ordered_moves(&mut self, to_move: Color) -> Vec<Coord> {
        let n = self.board.size();
        let center = Coord::new(n / 2, n / 2);

        let raw: Vec<Coord> = if self.limits.exhaustive_legal_moves || self.board.stone_count() == 0 {
            let mut all = Vec::with_capacity((n as usize) * (n as usize));
            for r in 0..n {
                for c in 0..n {
                    let coord = Coord::new(r, c);
                    if self.board.get(coord) == Cell::Empty {
                        all.push(coord);
                    }
                }
            }
            all
        } else {
            self.board.compute_move_masks().neighborhood_r2
        };

        let mut scored: Vec<(i32, Coord)> = Vec::with_capacity(raw.len());
        for c in raw {
            if !is_legal_stone(self.board, self.profile, to_move, c) {
                continue;
            }
            let own = self.board.cell_summary(c, to_move).score as i32;
            let opp = self.board.cell_summary(c, to_move.opponent()).score as i32;
            let center_bonus = 20 - i32::from(c.chebyshev_dist(center));
            scored.push((own * 2 + opp + center_bonus, c));
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        scored.into_iter().map(|(_, c)| c).collect()
    }

    /// Evaluates immediate terminal state for `to_move` before expanding children.
    /// Returns `Some((phi, delta))` from `to_move`'s perspective if terminal (in df-pn,
    /// `phi = 0, delta = INF` means `to_move` wins; `phi = INF, delta = 0` means `to_move` loses!).
    fn evaluate_terminal_or_immediate(&mut self, to_move: Color, last_move: Option<(Coord, Color)>) -> Option<(u32, u32)> {
        if let Some((lm, lcolor)) = last_move {
            if self.board.is_winning_move(lm, lcolor) {
                if lcolor == to_move {
                    return Some((0, INF));
                } else {
                    return Some((INF, 0));
                }
            }
        }
        if self.board.is_full() {
            return if to_move == self.root_attacker {
                Some((INF, 0))
            } else {
                Some((0, INF))
            };
        }
        None
    }

    /// Recursive MID (Multiple Iterative Deepening) core of Nagai's df-pn.
    fn mid(&mut self, to_move: Color, last_move: Option<(Coord, Color)>, th_phi: u32, th_delta: u32, ply: usize) {
        if !self.check_budget() {
            return;
        }
        self.nodes_explored += 1;

        if let Some((t_phi, t_delta)) = self.evaluate_terminal_or_immediate(to_move, last_move) {
            self.store_tt(
                to_move,
                TtEntry {
                    phi: t_phi,
                    delta: t_delta,
                    best_move: None,
                },
            );
            return;
        }

        if ply >= self.limits.max_ply {
            self.store_tt(
                to_move,
                TtEntry {
                    phi: 1,
                    delta: 1,
                    best_move: None,
                },
            );
            return;
        }

        let moves = self.generate_ordered_moves(to_move);
        if moves.is_empty() {
            self.store_tt(
                to_move,
                TtEntry {
                    phi: INF,
                    delta: 0,
                    best_move: None,
                },
            );
            return;
        }

        // O(1) immediate-win check via cached cell_summary (plus overline check for FiveOrMore).
        let win_rule = self.profile.win_rule_for(to_move);
        for &m in &moves {
            let sum = self.board.cell_summary(m, to_move);
            let wins = sum.fives > 0
                || (win_rule == fivefold_core::WinRule::FiveOrMore && sum.overlines > 0);
            if wins {
                self.store_tt(
                    to_move,
                    TtEntry {
                        phi: 0,
                        delta: INF,
                        best_move: Some(m),
                    },
                );
                return;
            }
        }

        let parent_key = ZOBRIST.hash_board(self.board, Some(to_move), self.profile.id);
        let child_keys: Vec<fivefold_core::ZobristKey> = moves
            .iter()
            .map(|&m| self.child_zobrist(parent_key, m, to_move))
            .collect();

        loop {
            if !self.check_budget() {
                return;
            }

            let mut best_idx = 0usize;
            let mut min_delta_c = INF;
            let mut second_min_delta_c = INF;
            let mut sum_phi_c: u64 = 0;

            for (i, &ck) in child_keys.iter().enumerate() {
                let child = self.lookup_tt_key(ck, to_move.opponent());
                sum_phi_c = sum_phi_c.saturating_add(u64::from(child.phi));
                if child.delta < min_delta_c {
                    second_min_delta_c = min_delta_c;
                    min_delta_c = child.delta;
                    best_idx = i;
                } else if child.delta < second_min_delta_c {
                    second_min_delta_c = child.delta;
                }
            }

            let phi = min_delta_c;
            let delta = sum_phi_c.min(u64::from(INF)) as u32;
            let best_move = moves[best_idx];

            if phi >= th_phi || delta >= th_delta || phi == 0 || delta == 0 {
                self.store_tt(
                    to_move,
                    TtEntry {
                        phi,
                        delta,
                        best_move: Some(best_move),
                    },
                );
                return;
            }

            let child_entry = self.lookup_tt_key(child_keys[best_idx], to_move.opponent());
            let child_th_phi = th_delta
                .saturating_sub(delta)
                .saturating_add(child_entry.phi)
                .min(INF);
            let eps = (second_min_delta_c / 8).max(1);
            let child_th_delta = th_phi.min(second_min_delta_c.saturating_add(eps));

            self.board.place_stone(best_move, to_move).ok();
            self.mid(
                to_move.opponent(),
                Some((best_move, to_move)),
                child_th_phi,
                child_th_delta,
                ply + 1,
            );
            let _ = self.board.remove_stone(best_move);
        }
    }

    /// Reconstructs a verified DAG from the transposition table when root is proved (`phi == 0` or `delta == 0`).
    fn extract_proof_dag(&mut self, root_to_move: Color, root_won: bool) -> ProofDag {
        let mut nodes = Vec::new();
        let mut visited: HashMap<(u64, u64, Color), u32> = HashMap::new();
        let root_id = self.build_dag_rec(
            root_to_move,
            root_won,
            &mut nodes,
            &mut visited,
            0,
        );
        ProofDag { root_id, nodes }
    }

    fn build_dag_rec(
        &mut self,
        to_move: Color,
        target_is_win_for_root: bool,
        nodes: &mut Vec<ProofDagNode>,
        visited: &mut HashMap<(u64, u64, Color), u32>,
        depth: usize,
    ) -> u32 {
        let zkey = ZOBRIST.hash_board(self.board, Some(to_move), self.profile.id);
        if let Some(&id) = visited.get(&(zkey.hi, zkey.lo, to_move)) {
            return id;
        }
        let id = nodes.len() as u32;
        visited.insert((zkey.hi, zkey.lo, to_move), id);

        let entry = self.lookup_tt(to_move);
        let is_or_for_winner = if target_is_win_for_root {
            to_move == self.root_attacker
        } else {
            to_move != self.root_attacker
        };

        let lemma = if self.limits.exhaustive_legal_moves {
            ReductionLemma::FullLegalExhaustive
        } else {
            ReductionLemma::HeuristicCutoff
        };

        nodes.push(ProofDagNode {
            id,
            zobrist_hex: zkey.to_hex(),
            to_move,
            node_kind: if is_or_for_winner {
                ProofNodeKind::OrNode
            } else {
                ProofNodeKind::AndNode
            },
            reduction_lemma: lemma.clone(),
            selected_move: if is_or_for_winner { entry.best_move } else { None },
            children: Vec::new(),
            proof_number: entry.phi,
            disproof_number: entry.delta,
        });

        if depth >= self.limits.max_ply || (entry.phi != 0 && entry.delta != 0) {
            return id;
        }

        let moves = self.generate_ordered_moves(to_move);
        let mut edges = Vec::new();
        if is_or_for_winner {
            if let Some(m) = entry.best_move {
                if self.board.place_stone(m, to_move).is_ok() {
                    let wins = self.board.is_winning_move(m, to_move);
                    let child_id = if wins {
                        let term_key = ZOBRIST.hash_board(
                            self.board,
                            Some(to_move.opponent()),
                            self.profile.id,
                        );
                        let tid = nodes.len() as u32;
                        nodes.push(ProofDagNode {
                            id: tid,
                            zobrist_hex: term_key.to_hex(),
                            to_move: to_move.opponent(),
                            node_kind: ProofNodeKind::TerminalWin,
                            reduction_lemma: ReductionLemma::TerminalFiveInARow,
                            selected_move: None,
                            children: Vec::new(),
                            proof_number: 0,
                            disproof_number: INF,
                        });
                        tid
                    } else {
                        self.build_dag_rec(
                            to_move.opponent(),
                            target_is_win_for_root,
                            nodes,
                            visited,
                            depth + 1,
                        )
                    };
                    let _ = self.board.remove_stone(m);
                    edges.push(ProofEdge {
                        move_played: m,
                        child_id,
                        threat_category: None,
                        opponent_counterwin_checked: true,
                    });
                }
            }
        } else {
            // AND node: expand ALL moves in this scope!
            for m in moves {
                if self.board.place_stone(m, to_move).is_err() {
                    continue;
                }
                let child_id = if self.board.is_winning_move(m, to_move) || self.board.is_full() {
                    let term_key = ZOBRIST.hash_board(
                        self.board,
                        Some(to_move.opponent()),
                        self.profile.id,
                    );
                    let tid = nodes.len() as u32;
                    nodes.push(ProofDagNode {
                        id: tid,
                        zobrist_hex: term_key.to_hex(),
                        to_move: to_move.opponent(),
                        node_kind: ProofNodeKind::TerminalLoss,
                        reduction_lemma: ReductionLemma::TerminalFiveInARow,
                        selected_move: None,
                        children: Vec::new(),
                        proof_number: INF,
                        disproof_number: 0,
                    });
                    tid
                } else {
                    self.build_dag_rec(
                        to_move.opponent(),
                        target_is_win_for_root,
                        nodes,
                        visited,
                        depth + 1,
                    )
                };
                let _ = self.board.remove_stone(m);
                edges.push(ProofEdge {
                    move_played: m,
                    child_id,
                    threat_category: None,
                    opponent_counterwin_checked: true,
                });
            }
        }

        nodes[id as usize].children = edges;
        id
    }
}

/// Executes df-pn proof-number search from `board` with `to_move` to play.
pub fn solve_dfpn(
    certificate_id: impl Into<String>,
    board: &mut Board,
    profile: &RuleProfile,
    opening_phase: &str,
    to_move: Color,
    limits: DfpnLimits,
) -> ProofCertificate {
    let start = Instant::now();
    let board_size = board.size();
    let root_zkey = ZOBRIST.hash_board(board, Some(to_move), profile.id);
    let root_stones = extract_root_stones(board);
    let search_kind = if limits.exhaustive_legal_moves {
        SearchKind::DfpnExhaustive
    } else {
        SearchKind::DfpnThreatFocused
    };

    let mut engine = DfpnEngine {
        board,
        profile,
        root_attacker: to_move,
        limits,
        start,
        nodes_explored: 0,
        aborted: None,
        tt: HashMap::new(),
    };

    engine.mid(to_move, None, INF, INF, 0);
    let root_tt = engine.lookup_tt(to_move);

    let (status, dag) = if root_tt.phi == 0 && limits.exhaustive_legal_moves {
        let dag = engine.extract_proof_dag(to_move, true);
        (
            ProofStatus::ProvedWin {
                winner: to_move,
                depth_bound: limits.max_ply,
                winning_move: root_tt.best_move,
            },
            dag,
        )
    } else if root_tt.delta == 0 && limits.exhaustive_legal_moves {
        let dag = engine.extract_proof_dag(to_move, false);
        (
            ProofStatus::ProvedLoss {
                loser: to_move,
                depth_bound: limits.max_ply,
            },
            dag,
        )
    } else {
        let reason = engine.aborted.unwrap_or(UnresolvedReason::DepthLimitReached);
        let root_node = ProofDagNode {
            id: 0,
            zobrist_hex: root_zkey.to_hex(),
            to_move,
            node_kind: ProofNodeKind::LemmaLeaf,
            reduction_lemma: ReductionLemma::HeuristicCutoff,
            selected_move: root_tt.best_move,
            children: Vec::new(),
            proof_number: root_tt.phi,
            disproof_number: root_tt.delta,
        };
        (
            ProofStatus::Unresolved {
                reason,
                nodes_explored: engine.nodes_explored,
                best_heuristic_move: root_tt.best_move,
            },
            ProofDag {
                root_id: 0,
                nodes: vec![root_node],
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
        attacker: to_move,
        to_move,
        search_kind,
        status,
        dag,
        nodes_explored: engine.nodes_explored,
        elapsed_ms: start.elapsed().as_millis() as u64,
        sha256_digest: String::new(),
    }
    .finalize_hash()
}
