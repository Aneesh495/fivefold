pub mod board;
pub mod coord;
pub mod error;
pub mod explain;
pub mod opening;
pub mod oracle;
pub mod patterns;
pub mod profile;
pub mod psq;
pub mod record;
pub mod renju;
pub mod symmetry;
pub mod zobrist;

pub use board::{Board, MoveMasks};
pub use coord::{Cell, Color, Coord, Direction, Seat, Symmetry};
pub use error::CoreError;
pub use explain::{explain_cell, CellExplanation};
pub use opening::{
    Action, DrawReason, GameOutcome, GameState, HistoryEntry, OpeningPhase, SwapDecision, WinReason,
};
pub use oracle::SlowBoardOracle;
pub use patterns::{CellPatternSummary, LineClassification, LinePattern, LineWindow};
pub use profile::{ForbiddenRuleSet, OpeningProtocol, RuleProfile, RuleProfileId, WinRule};
pub use psq::{export_psq, parse_psq_with_profile};
pub use record::{
    build_swap2_action_sequence, parse_sgf_with_profile, validate_and_replay_record,
    FivefoldRecord, InitialStone, ValidatedRecord,
};
pub use renju::{evaluate_black_move_renju, is_black_forbidden_renju, FoulKind, RenjuEvaluation};
pub use symmetry::{canonicalize_state, prove_symmetry_for_state, transform_board_proven, SymmetryProof};
pub use zobrist::{ZobristKey, ZobristTable, ZOBRIST};
