pub mod bitboard_patterns;
pub mod board;
pub mod board_history_diff;
pub mod board_metrics;
pub mod board_serialization;
pub mod canonical_openings;
pub mod compact_fen;
pub mod coord;
pub mod error;
pub mod explain;
pub mod gomocup_protocol;
pub mod line_index;
pub mod move_generator;
pub mod opening;
pub mod opening_atlas;
pub mod opening_book;
pub mod opening_validator;
pub mod oracle;
pub mod patterns;
pub mod player_stats;
pub mod profile;
pub mod psq;
pub mod record;
pub mod renju;
pub mod renju_curriculum;
pub mod renju_diagnostics;
pub mod sgf_exporter;
pub mod symmetry;
pub mod symmetry_group_table;
pub mod threat_matrix;
pub mod threat_patterns_table;
pub mod turn_clock;
pub mod word_study;
pub mod zobrist;

pub use bitboard_patterns::{
    find_fork_intersections, inspect_square_geometry, AxisAnatomy, SquareGeometryInspection,
};
pub use board::{Board, MoveMasks};
pub use board_history_diff::{
    render_ascii_board, BranchSummary, DiffTape, MoveDelta, PositionHashIndex,
    PositionIndexEntry, VariationNode, VariationTree,
};
pub use board_metrics::{
    analyze_board_spatial, compute_influence_heatmap, extension_frontier, find_stone_clusters,
    InfluenceCell, SpatialBoardReport, StoneCluster,
};
pub use board_serialization::{decode_board_binary, encode_board_binary, BinaryBoardSnapshot};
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
pub use gomocup_protocol::{
    format_gomocup_action_response, format_gomocup_xy, parse_gomocup_board_block,
    parse_gomocup_line, parse_gomocup_xy, reconstruct_board_moves, GomocupCommand,
    GomocupTurnOwner,
};
pub use line_index::{BoardGeometry, BoardWindowStats, FiveWindow};
pub use move_generator::{
    generate_legal_candidates, is_action_legal_in_state, CandidateGenPolicy,
    CandidateGenerationOutput, GeneratedCandidate,
};
pub use opening::{
    Action, DrawReason, GameOutcome, GameState, HistoryEntry, OpeningPhase, SwapDecision, WinReason,
};
pub use opening_atlas::{builtin_opening_atlas, filter_opening_atlas, OpeningAtlasEntry};
pub use opening_book::{builtin_opening_book, lookup_opening_book, OpeningBookEntry};
pub use opening_validator::{
    audit_opening_position, canonical_stones_signature, catalog_rif_openings_with_signatures,
    d4_symmetry_profile, filter_distinct_d4_proposals, positions_equivalent_d4,
    validate_soosyrv_proposals_distinct, validate_swap2_three_stone_opening, OpeningAuditReport,
};
pub use oracle::SlowBoardOracle;
pub use patterns::{CellPatternSummary, LineClassification, LinePattern, LineWindow};
pub use player_stats::{summarize_tournament_fairness, TournamentFairnessStats};
pub use profile::{ForbiddenRuleSet, OpeningProtocol, RuleProfile, RuleProfileId, WinRule};
pub use psq::{export_psq, parse_psq_with_profile};
pub use record::{
    build_swap2_action_sequence, parse_sgf_with_profile, validate_and_replay_record,
    FivefoldRecord, InitialStone, ValidatedRecord,
};
pub use renju::{evaluate_black_move_renju, is_black_forbidden_renju, FoulKind, RenjuEvaluation};
pub use renju_curriculum::{
    builtin_renju_curriculum, verify_all_renju_curriculum_cases, CurriculumVerificationSummary,
    RenjuCurriculumCase,
};
pub use renju_diagnostics::{
    audit_renju_board, compare_profile_legality_on_board, ProfileDivergenceSummary, RenjuBoardAudit,
    RenjuPromotionWitness,
};
pub use sgf_exporter::{
    check_opening_balance_invariants, export_annotated_sgf, AnnotatedGameExport, SgfExportOptions,
};
pub use symmetry::{canonicalize_state, prove_symmetry_for_state, transform_board_proven, SymmetryProof};
pub use symmetry_group_table::{
    analyze_quadrant_balance, compose_symmetries, describe_candidate_orbits, find_board_stabilizers, transform_stones_list,
    verify_d4_group_axioms, CandidateOrbitReport, QuadrantBalanceReport,
};
pub use threat_matrix::{
    build_threat_matrix, pattern_histogram, AxisThreatCell, CellThreatProfile, ThreatMatrix,
};
pub use threat_patterns_table::{detect_board_motifs, DetectedMotif, MotifKind};
pub use turn_clock::MatchClock;
pub use zobrist::{ZobristKey, ZobristTable, ZOBRIST};
