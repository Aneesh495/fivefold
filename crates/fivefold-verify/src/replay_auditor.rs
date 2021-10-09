use serde::{Deserialize, Serialize};

use fivefold_core::{
    validate_and_replay_record, Action, Color, FivefoldRecord, GameOutcome, GameState,
    OpeningPhase, RuleProfile, Seat, SlowBoardOracle, ZOBRIST,
};

/// Step-by-step independent audit result for a single `FivefoldRecord`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayAuditReport {
    pub record_id: String,
    pub profile_slug: String,
    pub passed: bool,
    pub root_zobrist_hex: String,
    pub final_zobrist_hex: String,
    pub plies_audited: usize,
    pub swap_transitions_observed: usize,
    pub winning_line_verified: bool,
    pub error: Option<String>,
}

/// Independently audits a `FivefoldRecord` ply by ply using `SlowBoardOracle` and Zobrist
/// verification, checking seat transitions and terminal winning lines.
pub fn audit_replay_record(record: &FivefoldRecord) -> ReplayAuditReport {
    let validated = match validate_and_replay_record(record) {
        Ok(v) => v.1,
        Err(e) => {
            return ReplayAuditReport {
                record_id: record.record_id.clone(),
                profile_slug: record.profile_slug.clone(),
                passed: false,
                root_zobrist_hex: String::new(),
                final_zobrist_hex: String::new(),
                plies_audited: 0,
                swap_transitions_observed: 0,
                winning_line_verified: false,
                error: Some(e.to_string()),
            }
        }
    };

    let Ok(profile) = RuleProfile::from_slug(&record.profile_slug) else {
        return ReplayAuditReport {
            record_id: record.record_id.clone(),
            profile_slug: record.profile_slug.clone(),
            passed: false,
            root_zobrist_hex: validated.root_zobrist_hex,
            final_zobrist_hex: validated.final_zobrist_hex,
            plies_audited: 0,
            swap_transitions_observed: 0,
            winning_line_verified: false,
            error: Some("unknown profile".to_string()),
        };
    };

    let mut st = GameState::new(profile.clone()).expect("valid profile");
    for init in &record.initial_stones {
        if st.board.place_stone(init.coord, init.color).is_err() {
            return ReplayAuditReport {
                record_id: record.record_id.clone(),
                profile_slug: record.profile_slug.clone(),
                passed: false,
                root_zobrist_hex: validated.root_zobrist_hex,
                final_zobrist_hex: validated.final_zobrist_hex,
                plies_audited: 0,
                swap_transitions_observed: 0,
                winning_line_verified: false,
                error: Some("failed placing initial stone".to_string()),
            };
        }
    }

    let mut plies = 0usize;
    let mut swaps = 0usize;

    for act in &record.actions {
        let prev_black_seat = st.black_seat;
        if let Action::PlaceStone { coord } = act {
            if matches!(st.phase, OpeningPhase::NormalPlay) {
                if let Some(color) = st.to_move_color {
                    if !record.allow_foul_loss
                        && !SlowBoardOracle::is_legal_normal_move(&st.board, &profile, color, *coord)
                    {
                        return ReplayAuditReport {
                            record_id: record.record_id.clone(),
                            profile_slug: record.profile_slug.clone(),
                            passed: false,
                            root_zobrist_hex: validated.root_zobrist_hex,
                            final_zobrist_hex: validated.final_zobrist_hex,
                            plies_audited: plies,
                            swap_transitions_observed: swaps,
                            winning_line_verified: false,
                            error: Some(format!("SlowBoardOracle rejected move {coord} at ply {plies}")),
                        };
                    }
                }
            }
        }
        if let Err(e) = st.apply_action_with_foul_loss(act.clone(), record.allow_foul_loss) {
            return ReplayAuditReport {
                record_id: record.record_id.clone(),
                profile_slug: record.profile_slug.clone(),
                passed: false,
                root_zobrist_hex: validated.root_zobrist_hex,
                final_zobrist_hex: validated.final_zobrist_hex,
                plies_audited: plies,
                swap_transitions_observed: swaps,
                winning_line_verified: false,
                error: Some(e.to_string()),
            };
        }
        if st.black_seat != prev_black_seat {
            swaps += 1;
        }
        plies += 1;
    }

    let winning_line_verified = match &st.phase {
        OpeningPhase::Finished(GameOutcome::Win {
            winner_color,
            winning_line,
            ..
        }) => {
            if winning_line.is_empty() {
                true
            } else {
                let win_rule = profile.win_rule_for(*winner_color);
                let expected_len = match win_rule {
                    fivefold_core::WinRule::FiveOrMore => winning_line.len() >= 5,
                    fivefold_core::WinRule::ExactlyFive => winning_line.len() == 5,
                };
                expected_len
                    && winning_line
                        .iter()
                        .all(|&c| st.board.get(c).color() == Some(*winner_color))
            }
        }
        _ => true,
    };

    let final_z = ZOBRIST.hash_state(&st).to_hex();
    let z_ok = final_z == validated.final_zobrist_hex;
    let _ = (Color::Black, Seat::PlayerOne);

    ReplayAuditReport {
        record_id: record.record_id.clone(),
        profile_slug: record.profile_slug.clone(),
        passed: winning_line_verified && z_ok,
        root_zobrist_hex: validated.root_zobrist_hex,
        final_zobrist_hex: final_z,
        plies_audited: plies,
        swap_transitions_observed: swaps,
        winning_line_verified,
        error: if z_ok {
            None
        } else {
            Some("final Zobrist mismatch".to_string())
        },
    }
}
