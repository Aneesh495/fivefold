use serde::{Deserialize, Serialize};

use crate::coord::{Color, Coord, Direction};
use crate::profile::WinRule;

/// Classified pattern along a single axis through a reference cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinePattern {
    None,
    One,
    ClosedTwo,
    OpenTwo,
    ClosedThree,
    OpenThree,
    ClosedFour,
    OpenFour,
    DoubleFourInLine,
    Five,
    Overline,
}

impl LinePattern {
    /// Tactical rank used for move ordering and static pattern scoring.
    #[inline]
    pub const fn tactical_rank(self) -> u16 {
        match self {
            Self::None => 0,
            Self::One => 1,
            Self::ClosedTwo => 4,
            Self::OpenTwo => 14,
            Self::ClosedThree => 22,
            Self::OpenThree => 110,
            Self::ClosedFour => 180,
            Self::OpenFour => 950,
            Self::DoubleFourInLine => 980,
            Self::Five => 10_000,
            Self::Overline => 10_000,
        }
    }
}

/// 13-cell local line window centered at index 6 (`[-6..=+6]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LineWindow {
    /// Bit `i` (0..13) is 1 iff cell `i - 6` holds a friendly stone.
    pub friendly: u16,
    /// Bit `i` (0..13) is 1 iff cell `i - 6` holds an opponent stone or is out of bounds.
    pub blocked: u16,
}

impl LineWindow {
    pub const CENTER: usize = 6;
    pub const LEN: usize = 13;

    #[inline]
    pub const fn empty() -> Self {
        Self {
            friendly: 0,
            blocked: 0,
        }
    }

    #[inline]
    pub const fn is_friendly(self, idx: usize) -> bool {
        (self.friendly & (1u16 << idx)) != 0
    }

    #[inline]
    pub const fn is_blocked(self, idx: usize) -> bool {
        (self.blocked & (1u16 << idx)) != 0
    }

    #[inline]
    pub const fn is_empty(self, idx: usize) -> bool {
        ((self.friendly | self.blocked) & (1u16 << idx)) == 0
    }

    /// Returns a new window with the center cell (index 6) occupied by a friendly stone.
    #[inline]
    pub const fn with_center_placed(self) -> Self {
        Self {
            friendly: self.friendly | (1u16 << Self::CENTER),
            blocked: self.blocked & !(1u16 << Self::CENTER),
        }
    }

    /// Evaluates the contiguous friendly run length passing through `idx` (assumes `idx` is friendly).
    #[inline]
    pub fn contiguous_run_at(self, idx: usize) -> u8 {
        if !self.is_friendly(idx) {
            return 0;
        }
        let mut count = 1u8;
        let mut i = idx;
        while i > 0 {
            i -= 1;
            if self.is_friendly(i) {
                count += 1;
            } else {
                break;
            }
        }
        let mut j = idx + 1;
        while j < Self::LEN {
            if self.is_friendly(j) {
                count += 1;
                j += 1;
            } else {
                break;
            }
        }
        count
    }

    /// Checks whether placing at `idx` completes a winning line under `win_rule`.
    #[inline]
    pub fn is_win_at(self, idx: usize, win_rule: WinRule) -> bool {
        let with_stone = Self {
            friendly: self.friendly | (1u16 << idx),
            blocked: self.blocked & !(1u16 << idx),
        };
        let run = with_stone.contiguous_run_at(idx);
        match win_rule {
            WinRule::FiveOrMore => run >= 5,
            WinRule::ExactlyFive => run == 5,
        }
    }

    /// Checks whether placing at `idx` creates a straight four (unbroken 4 with both outer ends
    /// empty and neither outer+1 cell friendly, so both ends make an exact 5).
    pub fn is_straight_four_at(self, idx: usize) -> bool {
        if !self.is_friendly(idx) {
            return false;
        }
        let mut left = idx;
        while left > 0 && self.is_friendly(left - 1) {
            left -= 1;
        }
        let mut right = idx;
        while right + 1 < Self::LEN && self.is_friendly(right + 1) {
            right += 1;
        }
        if right - left + 1 != 4 {
            return false;
        }
        if left == 0 || right + 1 >= Self::LEN {
            return false;
        }
        let left_end = left - 1;
        let right_end = right + 1;
        if !self.is_empty(left_end) || !self.is_empty(right_end) {
            return false;
        }
        // Check that neither end extends into an overline (6+ stones) when played.
        let left_outer_friendly = left_end > 0 && self.is_friendly(left_end - 1);
        let right_outer_friendly = right_end + 1 < Self::LEN && self.is_friendly(right_end + 1);
        !left_outer_friendly && !right_outer_friendly
    }

    /// Classifies the pattern created if a friendly stone is placed at `CENTER` (index 6).
    pub fn classify_if_placed(self, win_rule: WinRule) -> LineClassification {
        let w = self.with_center_placed();
        let run = w.contiguous_run_at(Self::CENTER);

        if run >= 6 {
            return LineClassification {
                pattern: match win_rule {
                    WinRule::FiveOrMore => LinePattern::Five,
                    WinRule::ExactlyFive => LinePattern::Overline,
                },
                five_completion_offsets: Vec::new(),
                straight_four_promotion_offsets: Vec::new(),
                fours_count: 0,
            };
        }
        if run == 5 {
            return LineClassification {
                pattern: LinePattern::Five,
                five_completion_offsets: Vec::new(),
                straight_four_promotion_offsets: Vec::new(),
                fours_count: 0,
            };
        }

        // Find all empty offsets within [-4..=+4] that complete a winning five (or 5+ under FiveOrMore).
        let mut five_makers = Vec::new();
        for idx in 2..=10 {
            if idx != Self::CENTER && w.is_empty(idx) {
                let test = Self {
                    friendly: w.friendly | (1u16 << idx),
                    blocked: w.blocked,
                };
                let test_run = test.contiguous_run_at(idx);
                let wins = match win_rule {
                    WinRule::FiveOrMore => test_run >= 5,
                    WinRule::ExactlyFive => test_run == 5,
                };
                if wins {
                    five_makers.push(idx as i8 - Self::CENTER as i8);
                }
            }
        }

        if five_makers.len() >= 2 {
            // Check if the two five-makers are the two ends of a single straight four.
            if five_makers.len() == 2 && w.is_straight_four_at(Self::CENTER) {
                return LineClassification {
                    pattern: LinePattern::OpenFour,
                    five_completion_offsets: five_makers,
                    straight_four_promotion_offsets: Vec::new(),
                    fours_count: 1,
                };
            }
            return LineClassification {
                pattern: LinePattern::DoubleFourInLine,
                five_completion_offsets: five_makers.clone(),
                straight_four_promotion_offsets: Vec::new(),
                fours_count: 2,
            };
        }
        if five_makers.len() == 1 {
            return LineClassification {
                pattern: LinePattern::ClosedFour,
                five_completion_offsets: five_makers,
                straight_four_promotion_offsets: Vec::new(),
                fours_count: 1,
            };
        }

        // Check for open-three promotion squares (empty offsets in [-4..=+4] that join CENTER in a straight four).
        let mut open_three_promos = Vec::new();
        for idx in 2..=10 {
            if idx != Self::CENTER && idx.abs_diff(Self::CENTER) <= 3 && w.is_empty(idx) {
                let test = Self {
                    friendly: w.friendly | (1u16 << idx),
                    blocked: w.blocked,
                };
                if test.is_straight_four_at(Self::CENTER) && test.is_straight_four_at(idx) {
                    open_three_promos.push(idx as i8 - Self::CENTER as i8);
                }
            }
        }
        if !open_three_promos.is_empty() {
            return LineClassification {
                pattern: LinePattern::OpenThree,
                five_completion_offsets: Vec::new(),
                straight_four_promotion_offsets: open_three_promos,
                fours_count: 0,
            };
        }

        // Classify closed-three, open-two, closed-two, and single stone by scanning 5-windows.
        let mut max_friendly_in_open_5 = 0u8;
        let mut unblocked_windows = 0u8;
        let mut open_two_windows = 0u8;
        for start in 2..=6 {
            let end = start + 4;
            let mask = ((1u16 << 5) - 1) << start;
            if (w.blocked & mask) == 0 {
                unblocked_windows += 1;
                let stones = (w.friendly & mask).count_ones() as u8;
                if stones > max_friendly_in_open_5 {
                    max_friendly_in_open_5 = stones;
                }
                // Check if 6-cell window [start-1..=end] or [start..=end+1] gives open two.
                if stones == 2 && start > 0 && end + 1 < Self::LEN {
                    let left_free = w.is_empty(start - 1);
                    let right_free = w.is_empty(end + 1);
                    if left_free && right_free {
                        open_two_windows += 1;
                    }
                }
            }
        }

        let pattern = if max_friendly_in_open_5 >= 3 {
            LinePattern::ClosedThree
        } else if open_two_windows >= 1 {
            LinePattern::OpenTwo
        } else if max_friendly_in_open_5 == 2 {
            LinePattern::ClosedTwo
        } else if unblocked_windows >= 1 {
            LinePattern::One
        } else {
            LinePattern::None
        };

        LineClassification {
            pattern,
            five_completion_offsets: Vec::new(),
            straight_four_promotion_offsets: Vec::new(),
            fours_count: 0,
        }
    }
}

/// Detailed classification for one axis through a candidate or occupied square.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineClassification {
    pub pattern: LinePattern,
    pub five_completion_offsets: Vec<i8>,
    pub straight_four_promotion_offsets: Vec<i8>,
    pub fours_count: u8,
}

/// Summary of patterns at one empty square for one color across all 4 axes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellPatternSummary {
    pub coord: Coord,
    pub color: Color,
    pub per_axis: [LinePattern; 4],
    pub fives: u8,
    pub overlines: u8,
    pub open_fours: u8,
    pub closed_fours: u8,
    pub total_fours: u8,
    pub open_threes: u8,
    pub closed_threes: u8,
    pub open_twos: u8,
    pub closed_twos: u8,
    pub score: u32,
}

impl CellPatternSummary {
    pub fn empty(coord: Coord, color: Color) -> Self {
        Self {
            coord,
            color,
            per_axis: [LinePattern::None; 4],
            fives: 0,
            overlines: 0,
            open_fours: 0,
            closed_fours: 0,
            total_fours: 0,
            open_threes: 0,
            closed_threes: 0,
            open_twos: 0,
            closed_twos: 0,
            score: 0,
        }
    }

    pub fn from_axes(coord: Coord, color: Color, axes: &[LineClassification; 4]) -> Self {
        let mut summary = Self::empty(coord, color);
        for (i, dir) in Direction::ALL.iter().enumerate() {
            let idx = dir.index();
            let p = axes[i].pattern;
            summary.per_axis[idx] = p;
            summary.score += u32::from(p.tactical_rank());
            summary.total_fours = summary.total_fours.saturating_add(axes[i].fours_count);
            match p {
                LinePattern::Five => summary.fives += 1,
                LinePattern::Overline => summary.overlines += 1,
                LinePattern::OpenFour => summary.open_fours += 1,
                LinePattern::DoubleFourInLine => {
                    summary.closed_fours += 2;
                }
                LinePattern::ClosedFour => summary.closed_fours += 1,
                LinePattern::OpenThree => summary.open_threes += 1,
                LinePattern::ClosedThree => summary.closed_threes += 1,
                LinePattern::OpenTwo => summary.open_twos += 1,
                LinePattern::ClosedTwo => summary.closed_twos += 1,
                LinePattern::One | LinePattern::None => {}
            }
        }
        summary
    }
}
