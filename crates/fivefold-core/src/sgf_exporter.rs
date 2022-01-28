use serde::{Deserialize, Serialize};

use fivefold_core_util::fmt_sgf_coord;
use crate::board::Board;
use crate::coord::{Color, Coord, Seat};
use crate::error::CoreError;
use crate::opening::{Action, GameOutcome, GameState, OpeningPhase, SwapDecision};
use crate::profile::{OpeningProtocol, RuleProfile};

mod fivefold_core_util {
    use crate::coord::Coord;

    pub fn fmt_sgf_coord(coord: Coord) -> String {
        let col = (b'a' + coord.col) as char;
        let row = (b'a' + coord.row) as char;
        format!("{col}{row}")
    }
}

/// Export options controlling annotation verbosity and embedded diagrams.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SgfExportOptions {
    pub player_one_name: String,
    pub player_two_name: String,
    pub event_name: String,
    pub include_phase_comments: bool,
    pub include_final_ascii: bool,
}

impl Default for SgfExportOptions {
    fn default() -> Self {
        Self {
            player_one_name: "Seat 1".to_string(),
            player_two_name: "Seat 2".to_string(),
            event_name: "Fivefold Match".to_string(),
            include_phase_comments: true,
            include_final_ascii: false,
        }
    }
}

/// Complete SGF + Markdown bundle produced from a `GameState`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnnotatedGameExport {
    pub profile_slug: String,
    pub profile_version: String,
    pub sgf_text: String,
    pub markdown_table: String,
    pub total_plies: usize,
    pub swap_occurred: bool,
}

/// Exports a full `GameState` (including Swap2 / Soosyrv-8 metadata, color swaps, 5th-move
/// proposals, and outcome tags) to an annotated SGF v4 string plus Markdown move sheet.
pub fn export_annotated_sgf(state: &GameState, opts: &SgfExportOptions) -> AnnotatedGameExport {
    let n = state.profile.board_size;
    let mut sgf = String::new();
    let result_tag = match &state.phase {
        OpeningPhase::Finished(GameOutcome::Win { winner_color, .. }) => match winner_color {
            Color::Black => "B+Win".to_string(),
            Color::White => "W+Win".to_string(),
        },
        OpeningPhase::Finished(GameOutcome::Draw { .. }) => "Draw".to_string(),
        _ => "Unfinished".to_string(),
    };

    sgf.push_str(&format!(
        "(;GM[4]FF[4]SZ[{}]EV[{}]PB[{}]PW[{}]RE[{}]RU[{}:{}]",
        n,
        escape_sgf(&opts.event_name),
        escape_sgf(&opts.player_one_name),
        escape_sgf(&opts.player_two_name),
        result_tag,
        state.profile.slug,
        state.profile.version
    ));

    let mut md = String::new();
    md.push_str(&format!(
        "# {} ({})\n\n",
        opts.event_name, state.profile.display_name
    ));
    md.push_str("| Ply | Seat | Action | Algebraic | Phase |\n");
    md.push_str("|---:|---|---|---|---|\n");

    let mut swap_occurred = false;
    for entry in &state.history {
        let seat_lbl = match entry.acting_seat {
            Seat::PlayerOne => "Seat1",
            Seat::PlayerTwo => "Seat2",
        };
        match &entry.action {
            Action::PlaceStone { coord } | Action::SelectFifthMove { coord } => {
                let col = entry.placed_color.unwrap_or(Color::Black);
                let prop = if col == Color::Black { "B" } else { "W" };
                let sgf_c = fmt_sgf_coord(*coord);
                sgf.push_str(&format!(";{prop}[{sgf_c}]"));
                if opts.include_phase_comments {
                    sgf.push_str(&format!(
                        "C[ply={} seat={} phase={}]",
                        entry.ply,
                        seat_lbl,
                        entry.prev_phase.label()
                    ));
                }
                let alg = coord.to_algebraic(n);
                md.push_str(&format!(
                    "| {} | {} | {:?} | {} | {} |\n",
                    entry.ply,
                    seat_lbl,
                    col,
                    alg,
                    entry.prev_phase.label()
                ));
            }
            Action::SwapChoice { decision } => {
                if *decision == SwapDecision::TakeWhite {
                    swap_occurred = true;
                }
                let code = match decision {
                    SwapDecision::TakeBlack => "KEEP_BLACK",
                    SwapDecision::TakeWhite => "SWAP_WHITE",
                    SwapDecision::PlaceTwoMore => "EXTEND_2",
                };
                sgf.push_str(&format!(";C[SWAP_DECISION:{seat_lbl}:{code}]"));
                md.push_str(&format!(
                    "| {} | {} | SwapChoice | {code} | {} |\n",
                    entry.ply,
                    seat_lbl,
                    entry.prev_phase.label()
                ));
            }
            Action::ProposeFifthMoves { candidates } => {
                let list_alg: Vec<String> = candidates.iter().map(|c| c.to_algebraic(n)).collect();
                let joined = list_alg.join(",");
                sgf.push_str(&format!(";C[PROPOSE_5:{joined}]"));
                md.push_str(&format!(
                    "| {} | {} | Propose5 | {joined} | {} |\n",
                    entry.ply,
                    seat_lbl,
                    entry.prev_phase.label()
                ));
            }
            Action::Resign { seat } => {
                sgf.push_str(&format!(";C[RESIGN:{seat:?}]"));
                md.push_str(&format!(
                    "| {} | {} | Resign | - | {} |\n",
                    entry.ply,
                    seat_lbl,
                    entry.prev_phase.label()
                ));
            }
        }
    }

    if opts.include_final_ascii {
        let diag = crate::board_history_diff::render_ascii_board(&state.board, None);
        sgf.push_str(&format!(";C[\n{}]", escape_sgf(&diag)));
    }
    sgf.push(')');

    AnnotatedGameExport {
        profile_slug: state.profile.slug.clone(),
        profile_version: state.profile.version.clone(),
        sgf_text: sgf,
        markdown_table: md,
        total_plies: state.history.len(),
        swap_occurred,
    }
}

fn escape_sgf(input: &str) -> String {
    input.replace('\\', "\\\\").replace(']', "\\]")
}

/// Computes stone-count and turn consistency diagnostics over any `Board` + `RuleProfile`.
pub fn check_opening_balance_invariants(board: &Board, profile: &RuleProfile) -> Result<(), CoreError> {
    let n = board.size();
    let mut b_cnt = 0usize;
    let mut w_cnt = 0usize;
    for r in 0..n {
        for c in 0..n {
            match board.get(Coord::new(r, c)).color() {
                Some(Color::Black) => b_cnt += 1,
                Some(Color::White) => w_cnt += 1,
                None => {}
            }
        }
    }
    if profile.opening_protocol == OpeningProtocol::Free && (b_cnt < w_cnt || b_cnt > w_cnt + 1) {
        return Err(CoreError::InconsistentPosition(format!(
            "unbalanced free-opening stone counts Black={b_cnt}, White={w_cnt}"
        )));
    }
    Ok(())
}
