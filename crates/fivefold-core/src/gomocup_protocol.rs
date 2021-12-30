use serde::{Deserialize, Serialize};

use crate::coord::{Color, Coord};
use crate::error::CoreError;
use crate::opening::Action;

/// Subset of the Gomocup / Piskvork AI engine text wire protocol.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GomocupCommand {
    Start { board_size: u8 },
    Restart,
    Turn { coord: Coord },
    Begin,
    Board { entries: Vec<(Coord, GomocupTurnOwner)>, swap2_mode: bool },
    Takeback { coord: Coord },
    Info { key: String, value: String },
    About,
    Play { coord: Coord },
    Swap2Board { phase_stones: Vec<Coord> },
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GomocupTurnOwner {
    Own,
    Opponent,
}

/// Parses a single line of Gomocup protocol command text (for non-block commands).
pub fn parse_gomocup_line(line: &str, board_size: u8) -> Result<GomocupCommand, CoreError> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Err(CoreError::RecordParse("empty Gomocup line".to_string()));
    }
    let mut parts = trimmed.split_whitespace();
    let cmd = parts
        .next()
        .ok_or_else(|| CoreError::RecordParse("missing command keyword".to_string()))?
        .to_ascii_uppercase();

    match cmd.as_str() {
        "START" => {
            let n_str = parts.next().unwrap_or("15");
            let n: u8 = n_str
                .parse()
                .map_err(|_| CoreError::RecordParse(format!("invalid START size '{n_str}'")))?;
            if !(5..=19).contains(&n) {
                return Err(CoreError::InvalidBoardSize(n));
            }
            Ok(GomocupCommand::Start { board_size: n })
        }
        "RESTART" => Ok(GomocupCommand::Restart),
        "BEGIN" => Ok(GomocupCommand::Begin),
        "ABOUT" => Ok(GomocupCommand::About),
        "END" => Ok(GomocupCommand::End),
        "TURN" => {
            let xy = parts
                .next()
                .ok_or_else(|| CoreError::RecordParse("TURN missing x,y".to_string()))?;
            let coord = parse_gomocup_xy(xy, board_size)?;
            Ok(GomocupCommand::Turn { coord })
        }
        "PLAY" => {
            let xy = parts
                .next()
                .ok_or_else(|| CoreError::RecordParse("PLAY missing x,y".to_string()))?;
            let coord = parse_gomocup_xy(xy, board_size)?;
            Ok(GomocupCommand::Play { coord })
        }
        "TAKEBACK" => {
            let xy = parts
                .next()
                .ok_or_else(|| CoreError::RecordParse("TAKEBACK missing x,y".to_string()))?;
            let coord = parse_gomocup_xy(xy, board_size)?;
            Ok(GomocupCommand::Takeback { coord })
        }
        "INFO" => {
            let key = parts
                .next()
                .ok_or_else(|| CoreError::RecordParse("INFO missing key".to_string()))?
                .to_ascii_lowercase();
            let rest: Vec<&str> = parts.collect();
            Ok(GomocupCommand::Info {
                key,
                value: rest.join(" "),
            })
        }
        other => Err(CoreError::RecordParse(format!(
            "unsupported Gomocup command '{other}'"
        ))),
    }
}

/// Parses a `BOARD` or `SWAP2BOARD` body consisting of `x,y,player` lines terminated by `DONE`.
pub fn parse_gomocup_board_block(
    lines: &[&str],
    board_size: u8,
    swap2_mode: bool,
) -> Result<GomocupCommand, CoreError> {
    let mut entries = Vec::new();
    let mut swap2_stones = Vec::new();

    for raw in lines {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.eq_ignore_ascii_case("DONE") {
            break;
        }
        let toks: Vec<&str> = trimmed.split(',').collect();
        if toks.len() < 2 {
            return Err(CoreError::RecordParse(format!(
                "invalid BOARD tuple '{trimmed}'"
            )));
        }
        let col_i: i16 = toks[0]
            .trim()
            .parse()
            .map_err(|_| CoreError::RecordParse(format!("bad x coord in '{trimmed}'")))?;
        let row_i: i16 = toks[1]
            .trim()
            .parse()
            .map_err(|_| CoreError::RecordParse(format!("bad y coord in '{trimmed}'")))?;
        let coord = Coord::checked(row_i, col_i, board_size)?;
        if swap2_mode {
            swap2_stones.push(coord);
        } else {
            let owner_num: u8 = toks
                .get(2)
                .ok_or_else(|| CoreError::RecordParse(format!("missing player field in '{trimmed}'")))?
                .trim()
                .parse()
                .map_err(|_| CoreError::RecordParse(format!("bad player id in '{trimmed}'")))?;
            let owner = match owner_num {
                1 => GomocupTurnOwner::Own,
                2 => GomocupTurnOwner::Opponent,
                _ => {
                    return Err(CoreError::RecordParse(format!(
                        "unsupported BOARD owner '{owner_num}' (expected 1 or 2)"
                    )))
                }
            };
            entries.push((coord, owner));
        }
    }

    if swap2_mode {
        Ok(GomocupCommand::Swap2Board {
            phase_stones: swap2_stones,
        })
    } else {
        Ok(GomocupCommand::Board {
            entries,
            swap2_mode: false,
        })
    }
}

/// Parses `x,y` Gomocup coordinates (0-indexed column `x`, row `y`).
pub fn parse_gomocup_xy(xy: &str, board_size: u8) -> Result<Coord, CoreError> {
    let mut split = xy.trim().split(',');
    let xs = split
        .next()
        .ok_or_else(|| CoreError::RecordParse(format!("missing x in '{xy}'")))?;
    let ys = split
        .next()
        .ok_or_else(|| CoreError::RecordParse(format!("missing y in '{xy}'")))?;
    let col: i16 = xs
        .trim()
        .parse()
        .map_err(|_| CoreError::RecordParse(format!("invalid x '{xs}'")))?;
    let row: i16 = ys
        .trim()
        .parse()
        .map_err(|_| CoreError::RecordParse(format!("invalid y '{ys}'")))?;
    Coord::checked(row, col, board_size)
}

/// Formats a Fivefold `Coord` as Gomocup `x,y` wire output (`col,row`).
#[inline]
pub fn format_gomocup_xy(coord: Coord) -> String {
    format!("{},{}", coord.col, coord.row)
}

/// Formats a Fivefold `Action` into Gomocup response syntax (including `SWAP` / Swap2 pairs).
pub fn format_gomocup_action_response(action: &Action, next_fifth: Option<Coord>) -> String {
    match action {
        Action::PlaceStone { coord } | Action::SelectFifthMove { coord } => {
            format_gomocup_xy(*coord)
        }
        Action::SwapChoice { decision } => match decision {
            crate::opening::SwapDecision::TakeWhite => "SWAP".to_string(),
            crate::opening::SwapDecision::TakeBlack => "KEEP".to_string(),
            crate::opening::SwapDecision::PlaceTwoMore => {
                if let Some(c5) = next_fifth {
                    format!("SWAP2 {}", format_gomocup_xy(c5))
                } else {
                    "SWAP2".to_string()
                }
            }
        },
        Action::ProposeFifthMoves { candidates } => candidates
            .iter()
            .map(|&c| format_gomocup_xy(c))
            .collect::<Vec<_>>()
            .join(" "),
        Action::Resign { .. } => "RESIGN".to_string(),
    }
}

/// Reconstructs ordered `(Coord, Color)` pairs from Gomocup `BOARD` entries assuming Alternating
/// Black/White play with `engine_color` mapped to `Own`.
pub fn reconstruct_board_moves(
    entries: &[(Coord, GomocupTurnOwner)],
    engine_color: Color,
) -> Vec<(Coord, Color)> {
    entries
        .iter()
        .map(|&(coord, owner)| {
            let color = match owner {
                GomocupTurnOwner::Own => engine_color,
                GomocupTurnOwner::Opponent => engine_color.opponent(),
            };
            (coord, color)
        })
        .collect()
}
