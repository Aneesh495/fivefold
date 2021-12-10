use std::collections::HashMap;
use serde::{Deserialize, Serialize};

use fivefold_core::{canonical_stones_signature, Board, Cell, Color, Coord, RuleProfile, Symmetry};

use crate::minimax::{solve_minimax_exact, MinimaxOutcome};

/// Exact game-theoretic tablebase outcome stored modulo D4 board symmetry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TablebaseVerdict {
    Win,
    Loss,
    Draw,
}

/// Canonical endgame tablebase entry anchored by D4 signature and stone count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndgameEntry {
    pub canonical_key: String,
    pub board_size: u8,
    pub stone_count: usize,
    pub to_move: Color,
    pub verdict: TablebaseVerdict,
    pub canonical_best_move: Option<Coord>,
}

/// Bounded-board exact endgame tablebase supporting insertion, D4 symmetry lookup, and
/// JSON round-trip persistence.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BoundedEndgameDb {
    pub profile_slug: String,
    pub board_size: u8,
    pub entries: HashMap<String, EndgameEntry>,
    pub lookup_hits: u64,
    pub lookup_misses: u64,
}

impl BoundedEndgameDb {
    pub fn new(profile: &RuleProfile) -> Self {
        Self {
            profile_slug: profile.slug.clone(),
            board_size: profile.board_size,
            entries: HashMap::new(),
            lookup_hits: 0,
            lookup_misses: 0,
        }
    }

    /// Computes canonical D4 lookup key and corresponding symmetry mapping `board` to its
    /// canonical form.
    pub fn canonical_key_with_symmetry(
        board: &Board,
        to_move: Color,
    ) -> (String, Symmetry) {
        let n = board.size();
        let mut stones = Vec::with_capacity(board.stone_count());
        for r in 0..n {
            for c in 0..n {
                let coord = Coord::new(r, c);
                if let Cell::Stone(color) = board.get(coord) {
                    stones.push((coord, color));
                }
            }
        }
        let target_sig = canonical_stones_signature(&stones, n);
        let mut chosen_sym = Symmetry::Identity;
        for sym in Symmetry::ALL {
            let mut tr: Vec<(Coord, Color)> = stones
                .iter()
                .map(|&(coord, color)| (sym.apply(coord, n), color))
                .collect();
            tr.sort_by_key(|&(c, color)| (c.row, c.col, color as u8));
            let s: Vec<String> = tr
                .iter()
                .map(|&(c, col)| {
                    format!(
                        "{}:{}",
                        if col == Color::Black { 'B' } else { 'W' },
                        c.to_algebraic(n)
                    )
                })
                .collect();
            if s.join(",") == target_sig {
                chosen_sym = sym;
                break;
            }
        }
        let key = format!("{target_sig}|{}", to_move.symbol());
        (key, chosen_sym)
    }

    /// Looks up a position in the endgame DB modulo D4 symmetry, transforming any stored best
    /// move back into `board`'s orientation.
    pub fn lookup(&mut self, board: &Board, to_move: Color) -> Option<(TablebaseVerdict, Option<Coord>)> {
        if board.size() != self.board_size {
            self.lookup_misses += 1;
            return None;
        }
        let (key, sym) = Self::canonical_key_with_symmetry(board, to_move);
        if let Some(entry) = self.entries.get(&key) {
            self.lookup_hits += 1;
            let mapped_move = entry
                .canonical_best_move
                .map(|m| sym.inverse().apply(m, board.size()));
            Some((entry.verdict.clone(), mapped_move))
        } else {
            self.lookup_misses += 1;
            None
        }
    }

    /// Solves `board` using exact minimax up to `(max_depth, max_nodes)` and stores the result
    /// modulo D4 when exact terminals were reached.
    pub fn solve_and_insert(
        &mut self,
        board: &mut Board,
        profile: &RuleProfile,
        to_move: Color,
        max_depth: usize,
        max_nodes: u64,
    ) -> Option<EndgameEntry> {
        if board.size() > 7 || board.size() != self.board_size {
            return None;
        }
        let res = solve_minimax_exact(board, profile, to_move, max_depth, max_nodes);
        if !res.reached_exact_terminals {
            return None;
        }
        let verdict = match res.outcome {
            MinimaxOutcome::Win => TablebaseVerdict::Win,
            MinimaxOutcome::Loss => TablebaseVerdict::Loss,
            MinimaxOutcome::DrawOrCutoff => TablebaseVerdict::Draw,
        };
        let (key, sym) = Self::canonical_key_with_symmetry(board, to_move);
        let canonical_best_move = res.best_move.map(|m| sym.apply(m, board.size()));
        let entry = EndgameEntry {
            canonical_key: key.clone(),
            board_size: board.size(),
            stone_count: board.stone_count(),
            to_move,
            verdict,
            canonical_best_move,
        };
        self.entries.insert(key, entry.clone());
        Some(entry)
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }
}
