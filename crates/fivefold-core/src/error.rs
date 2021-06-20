use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::coord::{Color, Coord};
use crate::opening::OpeningPhase;

/// Errors returned by core board, rule, opening, and record operations.
#[derive(Debug, Error, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoreError {
    #[error("coordinate {coord:?} is out of bounds for board size {board_size}")]
    OutOfBounds { coord: (i16, i16), board_size: u8 },

    #[error("invalid board size {0}; supported sizes are 5..=19")]
    InvalidBoardSize(u8),

    #[error("invalid algebraic coordinate '{0}'")]
    InvalidCoordString(String),

    #[error("square {coord} is already occupied by {occupant:?}")]
    OccupiedSquare { coord: Coord, occupant: Color },

    #[error("action {action} is not valid during opening phase {phase:?}")]
    WrongPhase { action: String, phase: OpeningPhase },

    #[error("cannot act after game has already terminated")]
    TerminalContinuation,

    #[error("nothing to undo in move history")]
    EmptyHistory,

    #[error("forbidden move for {color:?} at {coord}: {reason}")]
    ForbiddenMove {
        color: Color,
        coord: Coord,
        reason: String,
    },

    #[error("opening constraint violated at {coord}: {detail}")]
    OpeningConstraint { coord: Coord, detail: String },

    #[error("missing opening phase in imported record")]
    MissingOpeningPhase,

    #[error("inconsistent imported position: {0}")]
    InconsistentPosition(String),

    #[error("ambiguous record: {0}")]
    AmbiguousRecord(String),

    #[error("unknown rule profile '{0}'")]
    UnknownProfile(String),

    #[error("symmetry {symmetry} is not valid for this state: {reason}")]
    InvalidSymmetry { symmetry: String, reason: String },

    #[error("record parse error: {0}")]
    RecordParse(String),
}
