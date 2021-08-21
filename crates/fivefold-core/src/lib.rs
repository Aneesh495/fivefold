pub mod board;
pub mod canonical_openings;
pub mod compact_fen;
pub mod coord;
pub mod error;
pub mod explain;
pub mod line_index;
pub mod opening;
pub mod oracle;
pub mod patterns;
pub mod profile;
pub mod psq;
pub mod record;
pub mod renju;
pub mod renju_diagnostics;
pub mod symmetry;
pub mod zobrist;

pub use board::{Board, MoveMasks};
pub use canonical_openings::{
    classify_rif_three_stone_opening, rif_26_openings, RifOpeningEntry, RifOpeningFamily,
    RifOpeningMatch,
};
pub use compact_fen::{
    decode_compact_fen, encode_compact_fen, format_algebraic_history,
    parse_algebraic_move_sequence,
};
pub use coord::{Cell, Color, Coord, Direction, Seat, Symmetry};
pub use error::CoreError;
pub use explain::{explain_cell, CellExplanation};
pub use line_index::{BoardGeometry, BoardWindowStats, FiveWindow};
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
pub use renju_diagnostics::{
    audit_renju_board, compare_profile_legality_on_board, ProfileDivergenceSummary, RenjuBoardAudit,
    RenjuPromotionWitness,
};
pub use symmetry::{canonicalize_state, prove_symmetry_for_state, transform_board_proven, SymmetryProof};
pub use zobrist::{ZobristKey, ZobristTable, ZOBRIST};
