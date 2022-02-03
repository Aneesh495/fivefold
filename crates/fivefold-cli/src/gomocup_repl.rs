use std::io::{self, BufRead, Write};

use fivefold_core::{
    format_gomocup_action_response, parse_gomocup_board_block, parse_gomocup_line, Action, Color,
    Coord, GameState, GomocupCommand, OpeningPhase, RuleProfile, RuleProfileId, SwapDecision,
};
use fivefold_eval::PolicyValueNet;
use fivefold_search::{choose_engine_action, EngineConfig, EvalMode, SearchLimits};
use fivefold_threat::VcfLimits;

/// Executes an interactive or piped Gomocup/Piskvork wire protocol session on stdin/stdout.
pub fn run_gomocup_stdio_loop(profile: &RuleProfile, net: &PolicyValueNet) -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut reader = stdin.lock().lines();
    let mut state = GameState::new(profile.clone()).map_err(|e| e.to_string())?;
    let mut board_size = profile.board_size;
    let mut time_turn_ms: u64 = 500;

    while let Some(line_res) = reader.next() {
        let line = line_res.map_err(|e| e.to_string())?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let upper = trimmed.to_ascii_uppercase();
        if upper == "BOARD" || upper == "SWAP2BOARD" {
            let swap2_mode = upper == "SWAP2BOARD";
            let mut block_lines = Vec::new();
            while let Some(next_res) = reader.next() {
                let next_l = next_res.map_err(|e| e.to_string())?;
                let is_done = next_l.trim().eq_ignore_ascii_case("DONE");
                block_lines.push(next_l);
                if is_done {
                    break;
                }
            }
            let refs: Vec<&str> = block_lines.iter().map(|s| s.as_str()).collect();
            let cmd = parse_gomocup_board_block(&refs, board_size, swap2_mode)
                .map_err(|e| e.to_string())?;
            let reply = handle_gomocup_command(&mut state, &mut board_size, &mut time_turn_ms, cmd, net);
            if !reply.is_empty() {
                writeln!(out, "{reply}").map_err(|e| e.to_string())?;
                out.flush().map_err(|e| e.to_string())?;
            }
            continue;
        }

        let cmd = match parse_gomocup_line(trimmed, board_size) {
            Ok(c) => c,
            Err(e) => {
                writeln!(out, "ERROR {e}").map_err(|w| w.to_string())?;
                out.flush().map_err(|w| w.to_string())?;
                continue;
            }
        };
        if matches!(cmd, GomocupCommand::End) {
            break;
        }
        let reply = handle_gomocup_command(&mut state, &mut board_size, &mut time_turn_ms, cmd, net);
        if !reply.is_empty() {
            writeln!(out, "{reply}").map_err(|e| e.to_string())?;
            out.flush().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Processes one parsed `GomocupCommand` against `state` and returns its wire response string.
pub fn handle_gomocup_command(
    state: &mut GameState,
    board_size: &mut u8,
    time_turn_ms: &mut u64,
    cmd: GomocupCommand,
    net: &PolicyValueNet,
) -> String {
    match cmd {
        GomocupCommand::Start { board_size: n } => {
            *board_size = n;
            let pid = match n {
                5 => RuleProfileId::SmallFreestyle5,
                7 => RuleProfileId::SmallFreestyle7,
                9 => RuleProfileId::SmallFreestyle9,
                _ => state.profile.id,
            };
            if let Ok(fresh) = GameState::new(RuleProfile::from_id(pid)) {
                *state = fresh;
            }
            "OK".to_string()
        }
        GomocupCommand::Restart => {
            if let Ok(fresh) = GameState::new(state.profile.clone()) {
                *state = fresh;
            }
            "OK".to_string()
        }
        GomocupCommand::About => {
            "name=\"Fivefold\", version=\"0.1.0\", author=\"Fivefold Contributors\", country=\"US\", protocol=\"gomocup\""
                .to_string()
        }
        GomocupCommand::Info { key, value } => {
            if key == "timeout_turn" {
                if let Ok(ms) = value.trim().parse::<u64>() {
                    *time_turn_ms = ms.clamp(40, 10_000);
                }
            }
            String::new()
        }
        GomocupCommand::Begin => pick_and_apply_engine_reply(state, *time_turn_ms, net),
        GomocupCommand::Play { coord } => {
            match state.apply_action(Action::PlaceStone { coord }) {
                Ok(_) => "OK".to_string(),
                Err(e) => format!("ERROR {e}"),
            }
        }
        GomocupCommand::Turn { coord } => {
            if let Err(e) = state.apply_action(Action::PlaceStone { coord }) {
                return format!("ERROR {e}");
            }
            pick_and_apply_engine_reply(state, *time_turn_ms, net)
        }
        GomocupCommand::Takeback { .. } => {
            match state.undo() {
                Ok(_) => "OK".to_string(),
                Err(e) => format!("ERROR {e}"),
            }
        }
        GomocupCommand::Swap2Board { phase_stones } => {
            let mut s2 = GameState::new(RuleProfile::from_id(RuleProfileId::StandardSwap2))
                .unwrap_or_else(|_| state.clone());
            for (i, mv) in phase_stones.iter().copied().enumerate() {
                if i == 3 && matches!(s2.phase, OpeningPhase::Swap2FirstChoice) {
                    let _ = s2.apply_action(Action::SwapChoice {
                        decision: SwapDecision::PlaceTwoMore,
                    });
                }
                if let Err(e) = s2.apply_action(Action::PlaceStone { coord: mv }) {
                    return format!("ERROR {e}");
                }
            }
            *state = s2;
            pick_and_apply_engine_reply(state, *time_turn_ms, net)
        }
        GomocupCommand::Board { entries, .. } => {
            if let Ok(mut fresh) = GameState::new(state.profile.clone()) {
                for (c, owner) in entries {
                    let col = match owner {
                        fivefold_core::GomocupTurnOwner::Own => Color::Black,
                        fivefold_core::GomocupTurnOwner::Opponent => Color::White,
                    };
                    let _ = fresh.board.place_stone(c, col);
                }
                fresh.phase = OpeningPhase::NormalPlay;
                *state = fresh;
            }
            pick_and_apply_engine_reply(state, *time_turn_ms, net)
        }
        GomocupCommand::End => String::new(),
    }
}

fn pick_and_apply_engine_reply(state: &mut GameState, time_turn_ms: u64, net: &PolicyValueNet) -> String {
    if matches!(state.phase, OpeningPhase::Finished(_)) {
        return "ERROR game already finished".to_string();
    }
    let cfg = EngineConfig {
        search_limits: SearchLimits {
            max_depth: 5,
            max_nodes: 25_000,
            time_limit_ms: time_turn_ms,
            candidate_cap: 16,
        },
        vcf_limits: VcfLimits {
            max_depth: 9,
            max_nodes: 4_000,
            time_limit_ms: (time_turn_ms / 4).max(30),
        },
        ..Default::default()
    };
    let Some(advice) = choose_engine_action(state, EvalMode::LearnedBlended { net, value_weight: 0.25 }, cfg) else {
        return "ERROR no engine action available".to_string();
    };
    let act = advice.recommended_action.clone();
    if let Err(e) = state.apply_action(act.clone()) {
        return format!("ERROR {e}");
    }
    // If PlaceTwoMore was chosen in Swap2, return fallback center or leave normal move string.
    let next_fifth: Option<Coord> = None;
    format_gomocup_action_response(&act, next_fifth)
}
