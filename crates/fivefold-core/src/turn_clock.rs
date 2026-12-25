use serde::{Deserialize, Serialize};

use crate::coord::Seat;

/// Explicit time-control accounting for tournament and arena matches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchClock {
    pub initial_ms: u64,
    pub increment_ms: u64,
    pub per_move_cap_ms: u64,
    pub seat1_remaining_ms: u64,
    pub seat2_remaining_ms: u64,
    pub seat1_timeouts: usize,
    pub seat2_timeouts: usize,
}

impl MatchClock {
    pub fn new(initial_ms: u64, increment_ms: u64, per_move_cap_ms: u64) -> Self {
        Self {
            initial_ms,
            increment_ms,
            per_move_cap_ms,
            seat1_remaining_ms: initial_ms,
            seat2_remaining_ms: initial_ms,
            seat1_timeouts: 0,
            seat2_timeouts: 0,
        }
    }

    /// Allocates an honest move budget for `seat` respecting remaining clock and per-move cap.
    pub fn allocate_move_budget_ms(&self, seat: Seat) -> u64 {
        let rem = match seat {
            Seat::PlayerOne => self.seat1_remaining_ms,
            Seat::PlayerTwo => self.seat2_remaining_ms,
        };
        (rem / 20).max(25).min(self.per_move_cap_ms).min(rem.max(1))
    }

    /// Charges elapsed wall milliseconds to `seat`, applying Fischer increment and recording
    /// any honest timeout overrun.
    pub fn record_move_time(&mut self, seat: Seat, elapsed_ms: u64) -> bool {
        let (rem, to) = match seat {
            Seat::PlayerOne => (&mut self.seat1_remaining_ms, &mut self.seat1_timeouts),
            Seat::PlayerTwo => (&mut self.seat2_remaining_ms, &mut self.seat2_timeouts),
        };
        if elapsed_ms > *rem {
            *rem = 0;
            *to += 1;
            true
        } else {
            *rem = (*rem - elapsed_ms).saturating_add(self.increment_ms);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocation_never_exceeds_remaining_time_including_expired_clock() {
        let mut clock = MatchClock::new(100, 0, 50);
        for remaining in 0..=100 {
            clock.seat1_remaining_ms = remaining;
            assert!(clock.allocate_move_budget_ms(Seat::PlayerOne) <= remaining);
        }
        assert_eq!(clock.allocate_move_budget_ms(Seat::PlayerTwo), 25);
        assert!(clock.record_move_time(Seat::PlayerOne, 101));
        assert_eq!(clock.allocate_move_budget_ms(Seat::PlayerOne), 0);
    }
}
