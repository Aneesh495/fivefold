use std::collections::HashMap;
use serde::{Deserialize, Serialize};

use crate::board::Board;
use crate::compact_fen::{encode_compact_fen, format_algebraic_history};
use crate::coord::{Cell, Color, Coord};
use crate::error::CoreError;
use crate::opening::Action;
use crate::profile::{RuleProfile, RuleProfileId, WinRule};
use crate::zobrist::ZOBRIST;

#[inline]
fn board_hash64(board: &Board, profile_id: RuleProfileId) -> u64 {
    ZOBRIST.hash_board(board, None, profile_id).lo
}

/// Compact delta representing a single board transition along a replay or search branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveDelta {
    pub ply: usize,
    pub coord: Coord,
    pub color: Color,
    pub prev_cell: Cell,
    pub z_before: u64,
    pub z_after: u64,
}

impl MoveDelta {
    /// Applies this forward delta onto `board` and asserts Zobrist & occupancy consistency.
    pub fn apply_forward(&self, board: &mut Board, profile_id: RuleProfileId) -> Result<(), CoreError> {
        let cur_h = board_hash64(board, profile_id);
        if cur_h != self.z_before {
            return Err(CoreError::InconsistentPosition(format!(
                "delta forward zobrist mismatch at ply {}: expected {:016x}, got {:016x}",
                self.ply, self.z_before, cur_h
            )));
        }
        if board.get(self.coord) != self.prev_cell {
            if let Cell::Stone(occupant) = board.get(self.coord) {
                return Err(CoreError::OccupiedSquare {
                    coord: self.coord,
                    occupant,
                });
            }
            return Err(CoreError::InconsistentPosition(format!(
                "delta forward prev_cell mismatch at ply {}",
                self.ply
            )));
        }
        let mut candidate = board.clone();
        candidate.place_stone(self.coord, self.color)?;
        if board_hash64(&candidate, profile_id) != self.z_after {
            return Err(CoreError::InconsistentPosition(format!(
                "delta forward post-zobrist mismatch at ply {}",
                self.ply
            )));
        }
        *board = candidate;
        Ok(())
    }

    /// Reverts this delta on `board`, restoring the exact prior stone state and Zobrist key.
    pub fn apply_backward(&self, board: &mut Board, profile_id: RuleProfileId) -> Result<(), CoreError> {
        let cur_h = board_hash64(board, profile_id);
        if cur_h != self.z_after {
            return Err(CoreError::InconsistentPosition(format!(
                "delta backward zobrist mismatch at ply {}: expected {:016x}, got {:016x}",
                self.ply, self.z_after, cur_h
            )));
        }
        let mut candidate = board.clone();
        let removed = candidate.remove_stone(self.coord)?;
        if removed != self.color {
            return Err(CoreError::InconsistentPosition(format!(
                "removed unexpected stone {:?} at ply {}",
                removed, self.ply
            )));
        }
        if board_hash64(&candidate, profile_id) != self.z_before {
            return Err(CoreError::InconsistentPosition(format!(
                "delta backward restored zobrist mismatch at ply {}",
                self.ply
            )));
        }
        *board = candidate;
        Ok(())
    }
}

/// Sparse diff tape supporting fast forward/backward seeking and periodic keyframes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffTape {
    pub profile_id: RuleProfileId,
    pub board_size: u8,
    pub win_rule_black: WinRule,
    pub win_rule_white: WinRule,
    pub root_zobrist: u64,
    pub deltas: Vec<MoveDelta>,
    pub checkpoints: HashMap<usize, Vec<(Coord, Color)>>,
    pub checkpoint_stride: usize,
}

impl DiffTape {
    /// Creates an empty diff tape anchored at the given profile and stride.
    pub fn new(profile: &RuleProfile, checkpoint_stride: usize) -> Result<Self, CoreError> {
        let board = Board::for_profile(profile)?;
        let mut checkpoints = HashMap::new();
        checkpoints.insert(0, Vec::new());
        Ok(Self {
            profile_id: profile.id,
            board_size: profile.board_size,
            win_rule_black: profile.win_rule_black,
            win_rule_white: profile.win_rule_white,
            root_zobrist: board_hash64(&board, profile.id),
            deltas: Vec::new(),
            checkpoints,
            checkpoint_stride: checkpoint_stride.max(4),
        })
    }

    /// Builds a diff tape from an ordered slice of `(Coord, Color)` moves.
    pub fn from_moves(
        profile: &RuleProfile,
        moves: &[(Coord, Color)],
        checkpoint_stride: usize,
    ) -> Result<Self, CoreError> {
        let mut tape = Self::new(profile, checkpoint_stride)?;
        let mut board = Board::for_profile(profile)?;
        for &(coord, color) in moves {
            tape.push_move(&mut board, coord, color)?;
        }
        Ok(tape)
    }

    /// Appends one stone placement to both `board` and the delta tape.
    pub fn push_move(&mut self, board: &mut Board, coord: Coord, color: Color) -> Result<(), CoreError> {
        let z_before = board_hash64(board, self.profile_id);
        let prev_cell = board.get(coord);
        board.place_stone(coord, color)?;
        let z_after = board_hash64(board, self.profile_id);
        let ply = self.deltas.len() + 1;
        self.deltas.push(MoveDelta {
            ply,
            coord,
            color,
            prev_cell,
            z_before,
            z_after,
        });
        if ply % self.checkpoint_stride == 0 {
            self.checkpoints.insert(ply, collect_stones(board));
        }
        Ok(())
    }

    /// Truncates the tape back to `target_ply`, reverting `board` cleanly.
    pub fn truncate_to(&mut self, board: &mut Board, target_ply: usize) -> Result<(), CoreError> {
        if target_ply > self.deltas.len() {
            return Err(CoreError::RecordParse(format!(
                "requested ply {} exceeds tape length {}",
                target_ply,
                self.deltas.len()
            )));
        }
        // A failed rewind must not remove any moves or checkpoints, nor
        // leave the caller's board at an intermediate position.
        let mut candidate = board.clone();
        for delta in self.deltas[target_ply..].iter().rev() {
            delta.apply_backward(&mut candidate, self.profile_id)?;
        }
        self.deltas.truncate(target_ply);
        self.checkpoints.retain(|&ply, _| ply <= target_ply);
        *board = candidate;
        Ok(())
    }

    /// Materializes a fresh `Board` at `target_ply` using the nearest preceding checkpoint.
    pub fn materialize_at(&self, target_ply: usize) -> Result<Board, CoreError> {
        if target_ply > self.deltas.len() {
            return Err(CoreError::RecordParse(format!(
                "requested ply {} exceeds tape length {}",
                target_ply,
                self.deltas.len()
            )));
        }
        let best_cp = self
            .checkpoints
            .keys()
            .copied()
            .filter(|&k| k <= target_ply)
            .max()
            .unwrap_or(0);
        let mut board = Board::new(self.board_size, self.win_rule_black, self.win_rule_white)?;
        if let Some(stones) = self.checkpoints.get(&best_cp) {
            for &(coord, color) in stones {
                board.place_stone(coord, color)?;
            }
        }
        for delta in &self.deltas[best_cp..target_ply] {
            delta.apply_forward(&mut board, self.profile_id)?;
        }
        Ok(board)
    }

    /// Verifies that every delta and checkpoint round-trips to the identical board state.
    pub fn verify_integrity(&self) -> Result<u64, CoreError> {
        let mut board = Board::new(self.board_size, self.win_rule_black, self.win_rule_white)?;
        if board_hash64(&board, self.profile_id) != self.root_zobrist {
            return Err(CoreError::InconsistentPosition(
                "root zobrist mismatch in DiffTape".to_string(),
            ));
        }
        for delta in &self.deltas {
            delta.apply_forward(&mut board, self.profile_id)?;
            if let Some(cp) = self.checkpoints.get(&delta.ply) {
                let actual = collect_stones(&board);
                if &actual != cp {
                    return Err(CoreError::InconsistentPosition(format!(
                        "checkpoint mismatch at ply {}",
                        delta.ply
                    )));
                }
            }
        }
        let final_hash = board_hash64(&board, self.profile_id);
        for delta in self.deltas.iter().rev() {
            delta.apply_backward(&mut board, self.profile_id)?;
        }
        if board_hash64(&board, self.profile_id) != self.root_zobrist || board.stone_count() != 0 {
            return Err(CoreError::InconsistentPosition(
                "backward rewind did not return to empty root".to_string(),
            ));
        }
        Ok(final_hash)
    }
}

fn collect_stones(board: &Board) -> Vec<(Coord, Color)> {
    let mut out = Vec::with_capacity(board.stone_count() as usize);
    let n = board.size();
    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if let Some(col) = board.get(coord).color() {
                out.push((coord, col));
            }
        }
    }
    out
}

/// Tree node representing an annotated study variation line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariationNode {
    pub id: usize,
    pub parent: Option<usize>,
    pub mv: Option<(Coord, Color)>,
    pub algebraic: String,
    pub comment: String,
    pub eval_cp: Option<i32>,
    pub children: Vec<usize>,
}

/// Multi-branch variation tree supporting SGF/study tree export and traversal.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VariationTree {
    pub board_size: u8,
    pub profile_slug: String,
    pub nodes: Vec<VariationNode>,
    pub active_node: usize,
}

impl VariationTree {
    /// Initializes a variation tree with node `0` at the empty root.
    pub fn new(profile: &RuleProfile) -> Self {
        Self {
            board_size: profile.board_size,
            profile_slug: profile.slug.clone(),
            nodes: vec![VariationNode {
                id: 0,
                parent: None,
                mv: None,
                algebraic: "root".to_string(),
                comment: format!("Root ({})", profile.display_name),
                eval_cp: Some(0),
                children: Vec::new(),
            }],
            active_node: 0,
        }
    }

    /// Inserts or reuses a child move under `parent_id`, returning its node id.
    pub fn add_child(
        &mut self,
        parent_id: usize,
        coord: Coord,
        color: Color,
        comment: impl Into<String>,
        eval_cp: Option<i32>,
    ) -> Result<usize, CoreError> {
        if parent_id >= self.nodes.len() {
            return Err(CoreError::InconsistentPosition(format!(
                "unknown parent variation node {parent_id}"
            )));
        }
        if let Some(&existing) = self.nodes[parent_id]
            .children
            .iter()
            .find(|&&cid| self.nodes[cid].mv == Some((coord, color)))
        {
            return Ok(existing);
        }
        let id = self.nodes.len();
        let algebraic = coord.to_algebraic(self.board_size);
        self.nodes.push(VariationNode {
            id,
            parent: Some(parent_id),
            mv: Some((coord, color)),
            algebraic,
            comment: comment.into(),
            eval_cp,
            children: Vec::new(),
        });
        self.nodes[parent_id].children.push(id);
        self.active_node = id;
        Ok(id)
    }

    /// Returns the root-to-node move path for `node_id`.
    pub fn path_to(&self, node_id: usize) -> Vec<(Coord, Color)> {
        let mut rev = Vec::new();
        let mut cur = Some(node_id);
        while let Some(id) = cur {
            if let Some(node) = self.nodes.get(id) {
                if let Some(mv) = node.mv {
                    rev.push(mv);
                }
                cur = node.parent;
            } else {
                break;
            }
        }
        rev.reverse();
        rev
    }

    /// Materializes a board along the branch ending at `node_id`.
    pub fn board_at(&self, node_id: usize) -> Result<Board, CoreError> {
        let mut board = Board::new(self.board_size, WinRule::FiveOrMore, WinRule::FiveOrMore)?;
        for (coord, color) in self.path_to(node_id) {
            board.place_stone(coord, color)?;
        }
        Ok(board)
    }

    /// Returns all root-to-leaf variation summaries with algebraic move sequences.
    pub fn summarize_branches(&self) -> Vec<BranchSummary> {
        let mut out = Vec::new();
        for (idx, node) in self.nodes.iter().enumerate() {
            if node.children.is_empty() && idx > 0 {
                let path = self.path_to(idx);
                let line_parts: Vec<String> = path
                    .iter()
                    .enumerate()
                    .map(|(i, &(c, col))| {
                        format!(
                            "{}.{}:{}",
                            i + 1,
                            if col == Color::Black { 'B' } else { 'W' },
                            c.to_algebraic(self.board_size)
                        )
                    })
                    .collect();
                out.push(BranchSummary {
                    leaf_node_id: idx,
                    ply_count: path.len(),
                    algebraic_line: line_parts.join(" "),
                    terminal_eval_cp: node.eval_cp,
                    comment: node.comment.clone(),
                });
            }
        }
        let _ = (Action::Resign {
            seat: crate::coord::Seat::PlayerOne,
        }, format_algebraic_history);
        out
    }

    /// Exports the variation tree to multi-branch SGF syntax.
    pub fn to_sgf(&self) -> String {
        let mut out = format!("(;GM[4]FF[4]SZ[{}]", self.board_size);
        self.write_sgf_children(0, &mut out);
        out.push(')');
        out
    }

    fn write_sgf_children(&self, node_id: usize, out: &mut String) {
        let children = &self.nodes[node_id].children;
        if children.is_empty() {
            return;
        }
        if children.len() == 1 {
            let cid = children[0];
            self.write_sgf_node(cid, out);
            self.write_sgf_children(cid, out);
        } else {
            for &cid in children {
                out.push('(');
                self.write_sgf_node(cid, out);
                self.write_sgf_children(cid, out);
                out.push(')');
            }
        }
    }

    fn write_sgf_node(&self, node_id: usize, out: &mut String) {
        let node = &self.nodes[node_id];
        if let Some((coord, color)) = node.mv {
            let prop = if color == Color::Black { "B" } else { "W" };
            let col_ch = (b'a' + coord.col) as char;
            let row_ch = (b'a' + coord.row) as char;
            out.push_str(&format!(";{prop}[{col_ch}{row_ch}]"));
        }
        if !node.comment.is_empty() {
            let escaped = node.comment.replace(']', "\\]");
            out.push_str(&format!("C[{escaped}]"));
        }
    }
}

/// Summary of one leaf branch in a `VariationTree`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchSummary {
    pub leaf_node_id: usize,
    pub ply_count: usize,
    pub algebraic_line: String,
    pub terminal_eval_cp: Option<i32>,
    pub comment: String,
}

/// Renders an indexed ASCII diagram of `board` highlighting optional marker squares.
pub fn render_ascii_board(board: &Board, highlight: Option<Coord>) -> String {
    let n = board.size();
    let mut s = String::new();
    s.push_str("   ");
    for c in 0..n {
        let ch = (b'A' + c) as char;
        s.push(ch);
        s.push(' ');
    }
    s.push('\n');
    for r in 0..n {
        let rank = n - r;
        s.push_str(&format!("{rank:>2} "));
        for c in 0..n {
            let coord = Coord::new(r, c);
            let sym = match board.get(coord) {
                Cell::Stone(Color::Black) => {
                    if highlight == Some(coord) {
                        '#'
                    } else {
                        'X'
                    }
                }
                Cell::Stone(Color::White) => {
                    if highlight == Some(coord) {
                        '@'
                    } else {
                        'O'
                    }
                }
                Cell::Empty => {
                    if highlight == Some(coord) {
                        '*'
                    } else {
                        '.'
                    }
                }
            };
            s.push(sym);
            s.push(' ');
        }
        s.push('\n');
    }
    s
}

/// Builds a compact position index mapping canonical board Zobrist hashes to FEN and plies.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PositionHashIndex {
    pub entries: HashMap<u64, PositionIndexEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PositionIndexEntry {
    pub zobrist_hex: String,
    pub first_seen_ply: usize,
    pub occurrences: usize,
    pub stone_count: u16,
    pub sample_fen: Option<String>,
}

impl PositionHashIndex {
    /// Indexes all positions produced along a `GameState` replay or move sequence.
    pub fn record_board(
        &mut self,
        board: &Board,
        ply: usize,
        profile_id: RuleProfileId,
        state_opt: Option<&crate::opening::GameState>,
    ) {
        let z = board_hash64(board, profile_id);
        let entry = self.entries.entry(z).or_insert_with(|| PositionIndexEntry {
            zobrist_hex: format!("{z:016x}"),
            first_seen_ply: ply,
            occurrences: 0,
            stone_count: board.stone_count() as u16,
            sample_fen: state_opt.map(encode_compact_fen),
        });
        entry.occurrences += 1;
    }

    pub fn unique_positions(&self) -> usize {
        self.entries.len()
    }
}


#[cfg(test)]
mod atomic_tape_tests {
    use super::*;

    #[test]
    fn rejected_truncation_preserves_board_and_entire_tape() {
        let profile = RuleProfile::from_id(RuleProfileId::Freestyle15);
        let moves = [
            (Coord::new(7, 7), Color::Black),
            (Coord::new(7, 8), Color::White),
            (Coord::new(6, 7), Color::Black),
            (Coord::new(8, 8), Color::White),
            (Coord::new(5, 7), Color::Black),
        ];
        let original = DiffTape::from_moves(&profile, &moves, 4).unwrap();
        let mut tape = original.clone();
        let mut stale = original.materialize_at(4).unwrap();
        let stale_cells = stale.cells().to_vec();
        assert!(tape.truncate_to(&mut stale, 2).is_err());
        assert_eq!(tape.deltas, original.deltas);
        assert_eq!(tape.checkpoints, original.checkpoints);
        assert_eq!(stale.cells(), stale_cells.as_slice());

        let mut tape = original.clone();
        tape.deltas[2].z_after ^= 1;
        let saved = tape.clone();
        let mut board = original.materialize_at(5).unwrap();
        let cells = board.cells().to_vec();
        assert!(tape.truncate_to(&mut board, 1).is_err());
        assert_eq!(tape.deltas, saved.deltas);
        assert_eq!(tape.checkpoints, saved.checkpoints);
        assert_eq!(board.cells(), cells.as_slice());

        let mut tape = original.clone();
        assert!(tape.truncate_to(&mut board, 6).is_err());
        assert_eq!(board.cells(), cells.as_slice());
        assert_eq!(tape.deltas, original.deltas);
        let expected = original.materialize_at(2).unwrap();
        tape.truncate_to(&mut board, 2).unwrap();
        assert_eq!(board.cells(), expected.cells());
        assert_eq!(tape.deltas.len(), 2);
        assert!(tape.checkpoints.keys().all(|&ply| ply <= 2));
        tape.verify_integrity().unwrap();
    }
}
