use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Cell, Color, Coord, RuleProfile, WinRule};
use fivefold_threat::is_legal_stone;

/// Exact static-exchange / tempo-race verdict comparing attacker vs defender forcing speeds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TempoRaceVerdict {
    MoverWinsImmediately,
    OpponentForcesLossUnlessBlocked,
    MoverHoldsUnstoppableStraightFour,
    ActiveFourVsFourRace,
    BalancedNonForcing,
}

/// Tactical leaf assessment used by quiescence & alpha-beta to avoid mis-evaluating tempo races.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TempoRaceReport {
    pub to_move: Color,
    pub verdict: TempoRaceVerdict,
    pub mover_win_squares: Vec<Coord>,
    pub opp_win_squares: Vec<Coord>,
    pub mover_open_four_squares: Vec<Coord>,
    pub opp_open_four_squares: Vec<Coord>,
    pub suggested_forcing_move: Option<Coord>,
    pub static_bonus_cp: i32,
}

/// Scans `board` for immediate 5-completions, unstoppable straight-four formations, and closed
/// 4x4/4x3 race asymmetries from `to_move`'s perspective under `profile`.
pub fn resolve_tempo_race(
    board: &mut Board,
    profile: &RuleProfile,
    to_move: Color,
) -> TempoRaceReport {
    let n = board.size();
    let opp = to_move.opponent();
    let own_rule = profile.win_rule_for(to_move);
    let opp_rule = profile.win_rule_for(opp);

    let mut mover_wins = Vec::new();
    let mut opp_wins = Vec::new();
    let mut mover_sf = Vec::new();
    let mut opp_sf = Vec::new();
    let mut mover_fours = Vec::new();

    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if board.get(coord) != Cell::Empty {
                continue;
            }

            let own_ok = is_legal_stone(board, profile, to_move, coord);
            if own_ok {
                let s = board.cell_summary(coord, to_move);
                if s.fives > 0 || (own_rule == WinRule::FiveOrMore && s.overlines > 0) {
                    mover_wins.push(coord);
                } else if s.open_fours > 0 || s.closed_fours >= 2 {
                    mover_sf.push(coord);
                } else if s.closed_fours > 0 {
                    mover_fours.push(coord);
                }
            }

            let opp_ok = is_legal_stone(board, profile, opp, coord);
            if opp_ok {
                let s_opp = board.cell_summary(coord, opp);
                if s_opp.fives > 0 || (opp_rule == WinRule::FiveOrMore && s_opp.overlines > 0) {
                    opp_wins.push(coord);
                } else if s_opp.open_fours > 0 || s_opp.closed_fours >= 2 {
                    opp_sf.push(coord);
                }
            }
        }
    }

    let (verdict, suggested, bonus) = if !mover_wins.is_empty() {
        (TempoRaceVerdict::MoverWinsImmediately, Some(mover_wins[0]), 90_000)
    } else if opp_wins.len() >= 2 {
        (TempoRaceVerdict::OpponentForcesLossUnlessBlocked, Some(opp_wins[0]), -85_000)
    } else if opp_wins.len() == 1 {
        let block = opp_wins[0];
        let is_legal_block = is_legal_stone(board, profile, to_move, block);
        if is_legal_block {
            (TempoRaceVerdict::ActiveFourVsFourRace, Some(block), -1_500)
        } else {
            (TempoRaceVerdict::OpponentForcesLossUnlessBlocked, None, -85_000)
        }
    } else if !mover_sf.is_empty() {
        (TempoRaceVerdict::MoverHoldsUnstoppableStraightFour, Some(mover_sf[0]), 35_000)
    } else if !opp_sf.is_empty() {
        // Check if mover has an immediate four to counter or seize initiative.
        let mv = mover_fours.first().copied().or_else(|| opp_sf.first().copied());
        (TempoRaceVerdict::ActiveFourVsFourRace, mv, -9_000)
    } else if !mover_fours.is_empty() {
        (TempoRaceVerdict::ActiveFourVsFourRace, Some(mover_fours[0]), 650)
    } else {
        (TempoRaceVerdict::BalancedNonForcing, None, 0)
    };

    TempoRaceReport {
        to_move,
        verdict,
        mover_win_squares: mover_wins,
        opp_win_squares: opp_wins,
        mover_open_four_squares: mover_sf,
        opp_open_four_squares: opp_sf,
        suggested_forcing_move: suggested,
        static_bonus_cp: bonus,
    }
}
