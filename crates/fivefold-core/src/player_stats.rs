use serde::{Deserialize, Serialize};

use crate::coord::{Color, Seat};
use crate::opening::{Action, GameOutcome, GameState, OpeningPhase, SwapDecision};

/// Fairness and opening telemetry computed across a collection of completed `GameState`s.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TournamentFairnessStats {
    pub games_analyzed: usize,
    pub black_wins: usize,
    pub white_wins: usize,
    pub draws: usize,
    pub seat1_wins: usize,
    pub seat2_wins: usize,
    pub swap_white_count: usize,
    pub extend_two_count: usize,
    pub keep_black_count: usize,
    pub mean_plies: f64,
    pub black_win_rate: f64,
    pub seat1_win_rate: f64,
}

/// Aggregates Black/White win skew, Seat 1/Seat 2 fairness, and Swap2/Soosyrv decision counts
/// over completed or active `GameState` transcripts.
pub fn summarize_tournament_fairness(games: &[GameState]) -> TournamentFairnessStats {
    let mut black_wins = 0usize;
    let mut white_wins = 0usize;
    let mut draws = 0usize;
    let mut seat1_wins = 0usize;
    let mut seat2_wins = 0usize;
    let mut swap_white_count = 0usize;
    let mut extend_two_count = 0usize;
    let mut keep_black_count = 0usize;
    let mut total_plies = 0usize;

    for g in games {
        total_plies += g.history.len();
        for entry in &g.history {
            if let Action::SwapChoice { decision } = entry.action {
                match decision {
                    SwapDecision::TakeWhite => swap_white_count += 1,
                    SwapDecision::PlaceTwoMore => extend_two_count += 1,
                    SwapDecision::TakeBlack => keep_black_count += 1,
                }
            }
        }
        match &g.phase {
            OpeningPhase::Finished(GameOutcome::Win {
                winner_color,
                winner_seat,
                ..
            }) => {
                match winner_color {
                    Color::Black => black_wins += 1,
                    Color::White => white_wins += 1,
                }
                match winner_seat {
                    Seat::PlayerOne => seat1_wins += 1,
                    Seat::PlayerTwo => seat2_wins += 1,
                }
            }
            OpeningPhase::Finished(GameOutcome::Draw { .. }) => draws += 1,
            _ => {}
        }
    }

    let n = games.len().max(1) as f64;
    // An active transcript has no result. Include it in transcript-length
    // and opening counts, but do not count it as a loss for either seat.
    let completed = (black_wins + white_wins + draws).max(1) as f64;
    TournamentFairnessStats {
        games_analyzed: games.len(),
        black_wins,
        white_wins,
        draws,
        seat1_wins,
        seat2_wins,
        swap_white_count,
        extend_two_count,
        keep_black_count,
        mean_plies: (total_plies as f64) / n,
        black_win_rate: (black_wins as f64 + 0.5 * draws as f64) / completed,
        seat1_win_rate: (seat1_wins as f64 + 0.5 * draws as f64) / completed,
    }
}
