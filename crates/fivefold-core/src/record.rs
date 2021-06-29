use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::board::Board;
use crate::coord::{Cell, Color, Coord};
use crate::error::CoreError;
use crate::opening::{Action, GameOutcome, GameState, OpeningPhase, SwapDecision};
use crate::profile::{OpeningProtocol, RuleProfile};
use crate::zobrist::ZOBRIST;

/// Canonical versioned game record format for Fivefold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FivefoldRecord {
    pub schema_version: String,
    pub record_id: String,
    pub profile_slug: String,
    pub profile_version: String,
    pub opening_phase: String,
    pub board_size: u8,
    #[serde(default)]
    pub initial_stones: Vec<InitialStone>,
    pub actions: Vec<Action>,
    #[serde(default)]
    pub allow_foul_loss: bool,
    pub expected_outcome: Option<GameOutcome>,
    #[serde(default)]
    pub source_note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InitialStone {
    pub coord: Coord,
    pub color: Color,
}

/// Verified state summary after strictly replaying a `FivefoldRecord`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidatedRecord {
    pub record_id: String,
    pub profile_slug: String,
    pub final_phase: OpeningPhase,
    pub move_count: usize,
    pub root_zobrist_hex: String,
    pub final_zobrist_hex: String,
    pub sha256_digest: String,
}

impl FivefoldRecord {
    /// Exports a `GameState` into a canonical `FivefoldRecord`.
    pub fn from_game_state(record_id: impl Into<String>, state: &GameState, source_note: impl Into<String>) -> Self {
        let actions: Vec<Action> = state.history.iter().map(|h| h.action.clone()).collect();
        let expected_outcome = match &state.phase {
            OpeningPhase::Finished(outcome) => Some(outcome.clone()),
            _ => None,
        };
        let opening_phase = match state.profile.opening_protocol {
            OpeningProtocol::Free => "free",
            OpeningProtocol::Swap2 => "swap2",
            OpeningProtocol::Soosyrv8 => "soosyrv8",
        }
        .to_string();
        Self {
            schema_version: "fivefold-record-v1".to_string(),
            record_id: record_id.into(),
            profile_slug: state.profile.slug.clone(),
            profile_version: state.profile.version.clone(),
            opening_phase,
            board_size: state.profile.board_size,
            initial_stones: Vec::new(),
            actions,
            allow_foul_loss: false,
            expected_outcome,
            source_note: source_note.into(),
        }
    }

    /// Computes SHA-256 over the canonical JSON representation.
    pub fn content_sha256(&self) -> String {
        let json = serde_json::to_vec(self).unwrap_or_default();
        let mut hasher = Sha256::new();
        hasher.update(&json);
        let digest = hasher.finalize();
        digest.iter().map(|b| format!("{b:02x}")).collect()
    }
}

/// Strictly validates and replays a `FivefoldRecord`, rejecting missing opening phases,
/// inconsistent imported positions, terminal continuations, and ambiguous headers.
pub fn validate_and_replay_record(record: &FivefoldRecord) -> Result<(GameState, ValidatedRecord), CoreError> {
    if record.schema_version != "fivefold-record-v1" {
        return Err(CoreError::AmbiguousRecord(format!(
            "unsupported schema_version '{}'",
            record.schema_version
        )));
    }
    if record.opening_phase.trim().is_empty() {
        return Err(CoreError::MissingOpeningPhase);
    }

    let profile = RuleProfile::from_slug(&record.profile_slug)?;
    if record.board_size != profile.board_size {
        return Err(CoreError::AmbiguousRecord(format!(
            "record board_size {} conflicts with profile {} board_size {}",
            record.board_size, profile.slug, profile.board_size
        )));
    }
    if !record.profile_version.is_empty() && record.profile_version != profile.version {
        return Err(CoreError::AmbiguousRecord(format!(
            "record profile_version '{}' mismatches pinned '{}'",
            record.profile_version, profile.version
        )));
    }

    let expected_opening = match profile.opening_protocol {
        OpeningProtocol::Free => "free",
        OpeningProtocol::Swap2 => "swap2",
        OpeningProtocol::Soosyrv8 => "soosyrv8",
    };
    if record.opening_phase.trim().to_ascii_lowercase() != expected_opening {
        return Err(CoreError::AmbiguousRecord(format!(
            "opening_phase '{}' conflicts with profile '{}' protocol '{}'",
            record.opening_phase, profile.slug, expected_opening
        )));
    }

    let mut state = GameState::new(profile.clone())?;

    // Validate imported initial stones if present.
    if !record.initial_stones.is_empty() {
        if profile.opening_protocol != OpeningProtocol::Free {
            return Err(CoreError::InconsistentPosition(
                "initial_stones snapshot cannot skip mandatory Swap2/Soosyrv8 opening protocol without explicit action history".to_string(),
            ));
        }
        let mut black_count = 0usize;
        let mut white_count = 0usize;
        for st in &record.initial_stones {
            if st.coord.row >= profile.board_size || st.coord.col >= profile.board_size {
                return Err(CoreError::OutOfBounds {
                    coord: (i16::from(st.coord.row), i16::from(st.coord.col)),
                    board_size: profile.board_size,
                });
            }
            if state.board.get(st.coord) != Cell::Empty {
                return Err(CoreError::InconsistentPosition(format!(
                    "duplicate initial stone at {}",
                    st.coord
                )));
            }
            state.board.place_stone(st.coord, st.color)?;
            match st.color {
                Color::Black => black_count += 1,
                Color::White => white_count += 1,
            }
        }
        if black_count < white_count || black_count > white_count + 1 {
            return Err(CoreError::InconsistentPosition(format!(
                "impossible initial stone balance: Black={black_count}, White={white_count}"
            )));
        }
        let black_wins = state.board.has_winning_line(Color::Black).is_some();
        let white_wins = state.board.has_winning_line(Color::White).is_some();
        if black_wins && white_wins {
            return Err(CoreError::InconsistentPosition(
                "imported position has simultaneous winning lines for both colors".to_string(),
            ));
        }
        if black_wins || white_wins {
            return Err(CoreError::InconsistentPosition(
                "imported initial position is already terminal before any recorded action".to_string(),
            ));
        }
        state.to_move_color = Some(if black_count == white_count {
            Color::Black
        } else {
            Color::White
        });
        state.active_seat = state.seat_for_color(state.to_move_color.unwrap());
    }

    let root_zobrist_hex = ZOBRIST.hash_state(&state).to_hex();

    for action in &record.actions {
        state.apply_action_with_foul_loss(action.clone(), record.allow_foul_loss)?;
    }

    if let Some(expected) = &record.expected_outcome {
        match &state.phase {
            OpeningPhase::Finished(actual) if actual == expected => {}
            OpeningPhase::Finished(actual) => {
                return Err(CoreError::InconsistentPosition(format!(
                    "expected outcome {expected:?}, got {actual:?}"
                )));
            }
            other => {
                return Err(CoreError::InconsistentPosition(format!(
                    "expected finished outcome {expected:?}, but state ended in phase {other:?}"
                )));
            }
        }
    }

    let final_zobrist_hex = ZOBRIST.hash_state(&state).to_hex();
    let validated = ValidatedRecord {
        record_id: record.record_id.clone(),
        profile_slug: profile.slug,
        final_phase: state.phase.clone(),
        move_count: state.history.len(),
        root_zobrist_hex,
        final_zobrist_hex,
        sha256_digest: record.content_sha256(),
    };

    Ok((state, validated))
}

/// Parses a simple SGF (Smart Game Format) string with explicit `FF[4]GM[1]SZ[15]` and `;B[hh];W[hg]...`
/// into a `FivefoldRecord` under a specified profile. Rejects missing opening/rule declarations.
pub fn parse_sgf_with_profile(
    record_id: &str,
    sgf: &str,
    profile_slug: Option<&str>,
) -> Result<FivefoldRecord, CoreError> {
    let trimmed = sgf.trim();
    if !trimmed.starts_with('(') || !trimmed.ends_with(')') {
        return Err(CoreError::RecordParse(
            "SGF must begin with '(' and end with ')'".to_string(),
        ));
    }

    // Extract optional RU[...] and SZ[...] properties.
    let size = extract_sgf_prop(trimmed, "SZ")
        .map(|s| s.parse::<u8>())
        .transpose()
        .map_err(|_| CoreError::RecordParse("invalid SGF SZ property".to_string()))?
        .unwrap_or(15);

    let sgf_rule = extract_sgf_prop(trimmed, "RU");
    let resolved_slug = match (profile_slug, sgf_rule.as_deref()) {
        (Some(p), Some(r)) => {
            let p_prof = RuleProfile::from_slug(p)?;
            let r_prof = RuleProfile::from_slug(r)?;
            if p_prof.id != r_prof.id {
                return Err(CoreError::AmbiguousRecord(format!(
                    "explicit profile '{}' conflicts with SGF RU[{}]",
                    p, r
                )));
            }
            p_prof.slug
        }
        (Some(p), None) => RuleProfile::from_slug(p)?.slug,
        (None, Some(r)) => RuleProfile::from_slug(r)?.slug,
        (None, None) => return Err(CoreError::MissingOpeningPhase),
    };

    let profile = RuleProfile::from_slug(&resolved_slug)?;
    if size != profile.board_size {
        return Err(CoreError::AmbiguousRecord(format!(
            "SGF SZ[{size}] conflicts with profile '{}' size {}",
            profile.slug, profile.board_size
        )));
    }

    let mut actions = Vec::new();
    let bytes = trimmed.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b';' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i + 5 <= bytes.len() && (bytes[i] == b'B' || bytes[i] == b'W') && bytes[i + 1] == b'[' {
                let close = trimmed[i + 2..]
                    .find(']')
                    .ok_or_else(|| CoreError::RecordParse("unclosed SGF move bracket".to_string()))?;
                let coord_str = &trimmed[i + 2..i + 2 + close];
                if coord_str.len() != 2 {
                    return Err(CoreError::RecordParse(format!(
                        "invalid SGF move coordinate '{coord_str}'"
                    )));
                }
                let col = coord_str.as_bytes()[0].to_ascii_lowercase().wrapping_sub(b'a');
                let row = coord_str.as_bytes()[1].to_ascii_lowercase().wrapping_sub(b'a');
                let coord = Coord::checked(i16::from(row), i16::from(col), size)?;
                actions.push(Action::PlaceStone { coord });
                i += 2 + close + 1;
                continue;
            }
        }
        i += 1;
    }

    let opening_phase = match profile.opening_protocol {
        OpeningProtocol::Free => "free",
        OpeningProtocol::Swap2 => "swap2",
        OpeningProtocol::Soosyrv8 => "soosyrv8",
    }
    .to_string();

    Ok(FivefoldRecord {
        schema_version: "fivefold-record-v1".to_string(),
        record_id: record_id.to_string(),
        profile_slug: profile.slug,
        profile_version: profile.version,
        opening_phase,
        board_size: size,
        initial_stones: Vec::new(),
        actions,
        allow_foul_loss: false,
        expected_outcome: None,
        source_note: "Imported from SGF".to_string(),
    })
}

fn extract_sgf_prop(sgf: &str, key: &str) -> Option<String> {
    let needle = format!("{key}[");
    let pos = sgf.find(&needle)?;
    let rest = &sgf[pos + needle.len()..];
    let end = rest.find(']')?;
    Some(rest[..end].trim().to_string())
}

/// Helper to build a Swap2 record from 3/5 stone placements and swap decisions.
pub fn build_swap2_action_sequence(
    p1: Coord,
    p2: Coord,
    p3: Coord,
    first_choice: SwapDecision,
    extra_two: Option<(Coord, Coord, SwapDecision)>,
    rest: &[Coord],
) -> Result<Vec<Action>, CoreError> {
    let mut actions = vec![
        Action::PlaceStone { coord: p1 },
        Action::PlaceStone { coord: p2 },
        Action::PlaceStone { coord: p3 },
        Action::SwapChoice {
            decision: first_choice,
        },
    ];
    if first_choice == SwapDecision::PlaceTwoMore {
        let (p4, p5, second_choice) = extra_two.ok_or_else(|| {
            CoreError::AmbiguousRecord("PlaceTwoMore requires moves 4, 5, and second swap choice".to_string())
        })?;
        actions.push(Action::PlaceStone { coord: p4 });
        actions.push(Action::PlaceStone { coord: p5 });
        actions.push(Action::SwapChoice {
            decision: second_choice,
        });
    }
    for &c in rest {
        actions.push(Action::PlaceStone { coord: c });
    }
    Ok(actions)
}

/// Helper verifying board stone count matches history length when no initial stones exist.
pub fn verify_board_matches_history(state: &GameState, expected_stones: usize) -> Result<(), CoreError> {
    if state.board.stone_count() != expected_stones {
        return Err(CoreError::InconsistentPosition(format!(
            "board stone count {} != expected {}",
            state.board.stone_count(),
            expected_stones
        )));
    }
    let _ = Board::for_profile(&state.profile)?;
    Ok(())
}
