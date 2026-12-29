//! Browser-local, deterministic Fivefold rules and tactical analysis.
//! The same core validates every action. No server, model, or external state.
use fivefold_core::{Action, Cell, Coord, GameState, OpeningPhase, RuleProfile, CandidateGenPolicy,
    explain_cell, generate_legal_candidates, analyze_board_spatial};
use serde::Deserialize;
use serde_json::{json, Value};
#[cfg(target_arch="wasm32")]
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
#[serde(tag="operation", rename_all="snake_case")]
enum Command {
    Profiles,
    New { profile: String },
    State,
    Apply { action: Action },
    Undo,
    Inspect { coord: Coord },
    Candidates,
    Spatial,
}

struct Lab { game: GameState }

impl Lab {
    fn new() -> Self { Self { game: GameState::new(RuleProfile::from_slug("freestyle").unwrap()).unwrap() } }

    fn snapshot(&self) -> Value {
        let g = &self.game;
        let cells: Vec<_> = g.board.cells().iter().map(|cell| match cell {
            Cell::Empty => Value::Null,
            Cell::Stone(color) => json!(color),
        }).collect();
        let choices = if g.phase.is_choice_phase() && !matches!(g.phase, OpeningPhase::SoosyrvPropose5) {
            g.clone().legal_actions()
        } else { Vec::new() };
        json!({"profile":g.profile, "size":g.profile.board_size, "cells":cells,
            "phase":g.phase.label(), "phase_code":match g.phase {
                OpeningPhase::SoosyrvPropose5 => "propose",
                OpeningPhase::SoosyrvChoose5 => "select",
                _ if g.phase.is_terminal() => "finished",
                _ if g.phase.is_choice_phase() => "choice",
                _ => "place",
            }, "active_seat":g.active_seat, "to_move":g.to_move_color,
            "history":g.history.iter().map(|h| &h.action).collect::<Vec<_>>(),
            "choices": choices, "proposed":g.proposed_fifth_moves,
            "outcome":if let OpeningPhase::Finished(ref outcome)=g.phase {json!(outcome)} else {Value::Null}})
    }

    fn execute(&mut self, command: Command) -> Result<Value,String> {
        match command {
            Command::Profiles => Ok(json!(RuleProfile::all_builtin())),
            Command::New {profile} => {
                self.game=GameState::new(RuleProfile::from_slug(&profile).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
                Ok(self.snapshot())
            },
            Command::State => Ok(self.snapshot()),
            Command::Apply {action} => {
                // Never mutate the incumbent state on a rejected opening or illegal placement.
                let mut next=self.game.clone();
                next.apply_action(action).map_err(|e|e.to_string())?;
                self.game=next;
                Ok(self.snapshot())
            },
            Command::Undo => {
                let mut next=self.game.clone();
                next.undo().map_err(|e|e.to_string())?;
                self.game=next;
                Ok(self.snapshot())
            },
            Command::Inspect {coord} => {
                if coord.row>=self.game.profile.board_size || coord.col>=self.game.profile.board_size {
                    return Err("Intersection is outside the board.".into());
                }
                Ok(json!(explain_cell(&mut self.game,coord)))
            },
            Command::Candidates => {
                if !matches!(self.game.phase,OpeningPhase::NormalPlay) {
                    return Err("Tactical rankings apply during normal play, after the opening.".into());
                }
                let color=self.game.to_move_color.ok_or("No active stone color.")?;
                Ok(json!(generate_legal_candidates(&mut self.game.board,&self.game.profile,
                    color,CandidateGenPolicy::RadiusTwo,12)))
            },
            Command::Spatial => Ok(json!(analyze_board_spatial(&self.game.board,8)))
        }
    }

    fn dispatch(&mut self, text:&str) -> String {
        if text.len()>65536 { return json!({"error":"Command exceeds 64 KiB."}).to_string(); }
        let result=serde_json::from_str::<Command>(text).map_err(|e|e.to_string()).and_then(|cmd|self.execute(cmd));
        match result {Ok(value)=>json!({"value":value}),Err(error)=>json!({"error":error})}.to_string()
    }
}

#[cfg_attr(target_arch="wasm32", wasm_bindgen)]
pub struct BrowserGame { inner: Lab }

#[cfg_attr(target_arch="wasm32", wasm_bindgen)]
impl BrowserGame {
    #[cfg_attr(target_arch="wasm32", wasm_bindgen(constructor))]
    pub fn new() -> Self {Self {inner:Lab::new()}}
    pub fn dispatch(&mut self, input:&str)->String { self.inner.dispatch(input) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn req(l:&mut Lab, cmd:Value)->Value {
        let r:Value=serde_json::from_str(&l.dispatch(&cmd.to_string())).unwrap();
        assert!(r.get("error").is_none(),"{r}");
        r["value"].clone()
    }
    fn place(l:&mut Lab,r:u8,c:u8)->Value {
        req(l,json!({"operation":"apply","action":{"type":"place_stone","coord":{"row":r,"col":c}}}))
    }
    #[test]
    fn native_win_undo_and_rejected_move() {
        let mut l=Lab::new();
        for i in 0..4 {place(&mut l,7,i);place(&mut l,8,i);}
        let advice=req(&mut l,json!({"operation":"candidates"}));
        assert!(advice["must_play_win_moves"].as_array().unwrap().iter().any(|c|*c==json!({"row":7,"col":4})));
        let ending=place(&mut l,7,4);
        assert_eq!(ending["outcome"]["winner_color"],"black");
        let before=req(&mut l,json!({"operation":"state"}));
        let bad=l.dispatch(r#"{"operation":"apply","action":{"type":"place_stone","coord":{"row":0,"col":0}}}"#);
        assert!(serde_json::from_str::<Value>(&bad).unwrap().get("error").is_some());
        assert_eq!(req(&mut l,json!({"operation":"state"})),before);
        assert_eq!(req(&mut l,json!({"operation":"undo"}))["phase_code"],"place");
    }
    #[test]
    fn native_opening_and_inspection() {
        let mut l=Lab::new();
        req(&mut l,json!({"operation":"new","profile":"standard-swap2"}));
        place(&mut l,7,7);place(&mut l,7,8);
        let choice=place(&mut l,8,8);
        assert_eq!(choice["phase_code"],"choice");
        assert_eq!(choice["choices"].as_array().unwrap().len(),3);
        let play=req(&mut l,json!({"operation":"apply","action":{"type":"swap_choice","decision":"take_white"}}));
        assert_eq!(play["phase_code"],"place");
        let occupied=req(&mut l,json!({"operation":"inspect","coord":{"row":7,"col":7}}));
        assert_eq!(occupied["status_code"],"occupied");
    }
}
