use fivefold_core::{format_algebraic_history, FivefoldRecord, GameState};
use serde::{Deserialize, Serialize};

/// Summary transcript row for a completed arena or server match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchTranscript {
    pub match_id: String,
    pub profile_slug: String,
    pub profile_version: String,
    pub plies: usize,
    pub algebraic_moves: String,
    pub record: FivefoldRecord,
}

impl MatchTranscript {
    pub fn from_state(match_id: impl Into<String>, state: &GameState, note: impl Into<String>) -> Self {
        let id = match_id.into();
        let algebraic_moves = format_algebraic_history(state);
        let record = FivefoldRecord::from_game_state(id.clone(), state, note);
        Self {
            match_id: id,
            profile_slug: state.profile.slug.clone(),
            profile_version: state.profile.version.clone(),
            plies: state.history.len(),
            algebraic_moves,
            record,
        }
    }
}
