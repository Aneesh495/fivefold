use crate::board::Board;
use crate::coord::{Cell, Color, Coord, Seat};
use crate::error::CoreError;
use crate::opening::{Action, GameState, OpeningPhase};
use crate::profile::{OpeningProtocol, RuleProfile};

/// Parses a whitespace- or comma-separated algebraic move sequence (`"H8 H9 I9"`) into
/// `Action::PlaceStone` items validated against `board_size`.
pub fn parse_algebraic_move_sequence(
    input: &str,
    board_size: u8,
) -> Result<Vec<Action>, CoreError> {
    let mut actions = Vec::new();
    for token in input
        .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .map(str::trim)
        .filter(|t| !t.is_empty())
    {
        let coord = Coord::from_algebraic(token, board_size)?;
        actions.push(Action::PlaceStone { coord });
    }
    Ok(actions)
}

/// Formats stone-placement moves in a `GameState` as an algebraic transcript (`"H8 H9 I9 ..."`).
pub fn format_algebraic_history(state: &GameState) -> String {
    let n = state.profile.board_size;
    let mut parts = Vec::with_capacity(state.history.len());
    for h in &state.history {
        match &h.action {
            Action::PlaceStone { coord } => parts.push(coord.to_algebraic(n)),
            Action::SwapChoice { decision } => parts.push(format!("[{decision:?}]")),
            Action::ProposeFifthMoves { candidates } => {
                let cs: Vec<String> = candidates.iter().map(|c| c.to_algebraic(n)).collect();
                parts.push(format!("[propose:{}]", cs.join("/")));
            }
            Action::SelectFifthMove { coord } => parts.push(format!("[pick:{}]", coord.to_algebraic(n))),
            Action::Resign { seat } => parts.push(format!("[resign:{}]", seat.label())),
        }
    }
    parts.join(" ")
}

/// Encodes a `GameState` into a compact, explicit-profile FEN-like string:
/// `ff1:<profile_slug>:<phase_tag>:<black_seat>:<to_move>:<row0>/<row1>/...`
/// where each row run-length encodes empty squares as digits and `X`/`O` stones.
pub fn encode_compact_fen(state: &GameState) -> String {
    let n = state.profile.board_size;
    let mut rows = Vec::with_capacity(n as usize);
    for r in 0..n {
        let mut row_s = String::new();
        let mut empty_run = 0u8;
        for c in 0..n {
            match state.board.get(Coord::new(r, c)) {
                Cell::Empty => empty_run += 1,
                Cell::Stone(col) => {
                    if empty_run > 0 {
                        row_s.push_str(&empty_run.to_string());
                        empty_run = 0;
                    }
                    row_s.push(col.symbol());
                }
            }
        }
        if empty_run > 0 {
            row_s.push_str(&empty_run.to_string());
        }
        rows.push(row_s);
    }

    let phase_tag = match state.phase {
        OpeningPhase::NormalPlay => "normal",
        OpeningPhase::Swap2Place1 => "swap2_p1",
        OpeningPhase::Swap2Place2 => "swap2_p2",
        OpeningPhase::Swap2Place3 => "swap2_p3",
        OpeningPhase::Swap2FirstChoice => "swap2_c1",
        OpeningPhase::Swap2Place4 => "swap2_p4",
        OpeningPhase::Swap2Place5 => "swap2_p5",
        OpeningPhase::Swap2SecondChoice => "swap2_c2",
        OpeningPhase::SoosyrvMove1Center => "soosyrv_m1",
        OpeningPhase::SoosyrvMove2 => "soosyrv_m2",
        OpeningPhase::SoosyrvMove3 => "soosyrv_m3",
        OpeningPhase::SoosyrvSwap1 => "soosyrv_s1",
        OpeningPhase::SoosyrvMove4 => "soosyrv_m4",
        OpeningPhase::SoosyrvSwap2 => "soosyrv_s2",
        OpeningPhase::SoosyrvPropose5 => "soosyrv_p5",
        OpeningPhase::SoosyrvChoose5 => "soosyrv_c5",
        OpeningPhase::Finished(_) => "finished",
    };

    let bseat = match state.black_seat {
        Seat::PlayerOne => "p1",
        Seat::PlayerTwo => "p2",
    };
    let turn = match state.to_move_color {
        Some(Color::Black) => "X",
        Some(Color::White) => "O",
        None => "-",
    };

    format!(
        "ff1:{}:{}:{}:{}:{}",
        state.profile.slug,
        phase_tag,
        bseat,
        turn,
        rows.join("/")
    )
}

/// Decodes a compact `ff1:...` position string, strictly rejecting missing profile/opening tags,
/// terminal positions, or impossible stone counts.
pub fn decode_compact_fen(fen: &str) -> Result<GameState, CoreError> {
    let parts: Vec<&str> = fen.trim().split(':').collect();
    if parts.len() != 6 || parts[0] != "ff1" {
        return Err(CoreError::RecordParse(
            "compact FEN must have 6 colon-separated fields starting with 'ff1'".to_string(),
        ));
    }
    let profile = RuleProfile::from_slug(parts[1])?;
    let phase_tag = parts[2];
    if phase_tag.is_empty() {
        return Err(CoreError::MissingOpeningPhase);
    }

    let phase = match phase_tag {
        "normal" => OpeningPhase::NormalPlay,
        "swap2_p1" => OpeningPhase::Swap2Place1,
        "swap2_p2" => OpeningPhase::Swap2Place2,
        "swap2_p3" => OpeningPhase::Swap2Place3,
        "swap2_c1" => OpeningPhase::Swap2FirstChoice,
        "swap2_p4" => OpeningPhase::Swap2Place4,
        "swap2_p5" => OpeningPhase::Swap2Place5,
        "swap2_c2" => OpeningPhase::Swap2SecondChoice,
        "soosyrv_m1" => OpeningPhase::SoosyrvMove1Center,
        "soosyrv_m2" => OpeningPhase::SoosyrvMove2,
        "soosyrv_m3" => OpeningPhase::SoosyrvMove3,
        "soosyrv_s1" => OpeningPhase::SoosyrvSwap1,
        "soosyrv_m4" => OpeningPhase::SoosyrvMove4,
        "soosyrv_s2" => OpeningPhase::SoosyrvSwap2,
        "soosyrv_p5" => OpeningPhase::SoosyrvPropose5,
        "soosyrv_c5" => OpeningPhase::SoosyrvChoose5,
        "finished" => {
            return Err(CoreError::TerminalContinuation);
        }
        other => {
            return Err(CoreError::AmbiguousRecord(format!(
                "unknown FEN opening phase '{other}'"
            )));
        }
    };

    // Validate protocol compatibility with profile.
    match profile.opening_protocol {
        OpeningProtocol::Free if phase_tag.starts_with("swap2_") || phase_tag.starts_with("soosyrv_") => {
            return Err(CoreError::AmbiguousRecord(format!(
                "phase '{phase_tag}' incompatible with free profile '{}'",
                profile.slug
            )));
        }
        OpeningProtocol::Swap2 if phase_tag.starts_with("soosyrv_") => {
            return Err(CoreError::AmbiguousRecord(format!(
                "phase '{phase_tag}' incompatible with swap2 profile '{}'",
                profile.slug
            )));
        }
        OpeningProtocol::Soosyrv8 if phase_tag.starts_with("swap2_") => {
            return Err(CoreError::AmbiguousRecord(format!(
                "phase '{phase_tag}' incompatible with soosyrv8 profile '{}'",
                profile.slug
            )));
        }
        _ => {}
    }

    let black_seat = match parts[3] {
        "p1" => Seat::PlayerOne,
        "p2" => Seat::PlayerTwo,
        other => {
            return Err(CoreError::RecordParse(format!(
                "invalid black seat '{other}'"
            )))
        }
    };
    let white_seat = black_seat.other();
    let to_move_color = match parts[4] {
        "X" => Some(Color::Black),
        "O" => Some(Color::White),
        "-" => None,
        other => {
            return Err(CoreError::RecordParse(format!(
                "invalid to_move marker '{other}'"
            )))
        }
    };

    let n = profile.board_size;
    let row_strs: Vec<&str> = parts[5].split('/').collect();
    if row_strs.len() != n as usize {
        return Err(CoreError::InconsistentPosition(format!(
            "expected {} rows in FEN grid, got {}",
            n,
            row_strs.len()
        )));
    }

    let mut board = Board::for_profile(&profile)?;
    for (r_idx, row_s) in row_strs.iter().enumerate() {
        let mut c_idx = 0usize;
        let bytes = row_s.as_bytes();
        let mut pos = 0usize;
        while pos < bytes.len() {
            let b = bytes[pos];
            if b.is_ascii_digit() {
                let mut val = 0usize;
                while pos < bytes.len() && bytes[pos].is_ascii_digit() {
                    val = val * 10 + usize::from(bytes[pos] - b'0');
                    pos += 1;
                }
                c_idx += val;
            } else if b == b'X' || b == b'O' {
                if c_idx >= n as usize {
                    return Err(CoreError::InconsistentPosition(format!(
                        "row {r_idx} exceeds board width {n}"
                    )));
                }
                let color = if b == b'X' { Color::Black } else { Color::White };
                board.place_stone(Coord::new(r_idx as u8, c_idx as u8), color)?;
                c_idx += 1;
                pos += 1;
            } else {
                return Err(CoreError::RecordParse(format!(
                    "unexpected character '{}' in FEN grid",
                    b as char
                )));
            }
        }
        if c_idx != n as usize {
            return Err(CoreError::InconsistentPosition(format!(
                "row {r_idx} decoded width {c_idx} != {n}"
            )));
        }
    }

    let (b_cnt, w_cnt) = board.stone_counts();
    if b_cnt < w_cnt || b_cnt > w_cnt + 1 {
        return Err(CoreError::InconsistentPosition(format!(
            "impossible stone balance in FEN: Black={b_cnt}, White={w_cnt}"
        )));
    }
    let black_wins = board.has_winning_line(Color::Black).is_some();
    let white_wins = board.has_winning_line(Color::White).is_some();
    if black_wins && white_wins {
        return Err(CoreError::InconsistentPosition(
            "simultaneous winning lines for both colors in FEN".to_string(),
        ));
    }

    // A compact record has no terminal outcome witness. A winning line or
    // exhausted board cannot become an active position merely by changing
    // the phase tag to "normal".
    if black_wins || white_wins || board.is_full() {
        return Err(CoreError::TerminalContinuation);
    }

    let active_seat = match to_move_color {
        Some(Color::Black) => black_seat,
        Some(Color::White) => white_seat,
        None => match phase {
            OpeningPhase::Swap2FirstChoice | OpeningPhase::SoosyrvSwap1 => Seat::PlayerTwo,
            OpeningPhase::Swap2SecondChoice => Seat::PlayerOne,
            OpeningPhase::SoosyrvSwap2 | OpeningPhase::SoosyrvPropose5 => black_seat,
            OpeningPhase::SoosyrvChoose5 => white_seat,
            _ => Seat::PlayerOne,
        },
    };

    Ok(GameState {
        profile,
        board,
        phase,
        black_seat,
        white_seat,
        active_seat,
        to_move_color,
        proposed_fifth_moves: Vec::new(),
        history: Vec::new(),
    })
}
