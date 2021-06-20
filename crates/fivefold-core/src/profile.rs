use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// Canonical rule profile identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleProfileId {
    Freestyle15,
    StandardSwap2,
    RenjuRifDirect,
    RenjuRifSoosyrv8,
    SmallFreestyle5,
    SmallFreestyle7,
    SmallFreestyle9,
    SmallExact5_9,
}

/// Line completion win condition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WinRule {
    /// Five or more contiguous stones win immediately.
    FiveOrMore,
    /// Only an unbroken line of exactly five stones wins; six or more does not win.
    ExactlyFive,
}

/// Forbidden move rules for a player color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForbiddenRuleSet {
    /// No move restrictions beyond empty-square placement.
    None,
    /// RIF Renju restrictions: overline (6+), double-four (4x4), recursive double-three (3x3),
    /// with exact-five win precedence overriding any simultaneous foul.
    RenjuRif,
}

/// Opening protocol governing initial stone placement and color assignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpeningProtocol {
    /// Direct alternating play starting with Black on move 1.
    Free,
    /// RIF Gomoku Swap2: P1 places 3 stones (B, W, B); P2 chooses Black, White, or places
    /// 2 more stones (W, B) after which P1 chooses Black or White.
    Swap2,
    /// Pinned RIF Renju Soosyrv-8 opening: Black 1 at center, White 2 in 3x3, Black 3 in 5x5,
    /// optional swap, White 4 anywhere, optional swap, Black 5 proposes up to 8 candidates,
    /// White picks one candidate and plays 6th move.
    Soosyrv8,
}

/// Complete specification of a Fivefold rule profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleProfile {
    pub id: RuleProfileId,
    pub slug: String,
    pub display_name: String,
    pub version: String,
    pub board_size: u8,
    pub win_rule_black: WinRule,
    pub win_rule_white: WinRule,
    pub black_forbidden: ForbiddenRuleSet,
    pub white_forbidden: ForbiddenRuleSet,
    pub opening_protocol: OpeningProtocol,
    pub symmetric_rules: bool,
    pub tournament_claim_mapping: String,
    pub policy_limits: Vec<String>,
}

impl RuleProfile {
    /// Constructs one of the built-in pinned rule profiles.
    pub fn from_id(id: RuleProfileId) -> Self {
        match id {
            RuleProfileId::Freestyle15 => Self {
                id,
                slug: "freestyle".to_string(),
                display_name: "Freestyle Gomoku (15x15)".to_string(),
                version: "fivefold-freestyle-v1.0".to_string(),
                board_size: 15,
                win_rule_black: WinRule::FiveOrMore,
                win_rule_white: WinRule::FiveOrMore,
                black_forbidden: ForbiddenRuleSet::None,
                white_forbidden: ForbiddenRuleSet::None,
                opening_protocol: OpeningProtocol::Free,
                symmetric_rules: true,
                tournament_claim_mapping: "Maps directly to unrestricted free-opening Gomoku (5+ wins for both colors).".to_string(),
                policy_limits: vec![
                    "Freestyle 15x15 first-player advantage (Allis 1994) does not transfer to Swap2 or Renju.".to_string(),
                    "Bounded engine searches remain heuristic unless accompanied by an independently verified proof certificate.".to_string(),
                ],
            },
            RuleProfileId::StandardSwap2 => Self {
                id,
                slug: "standard-swap2".to_string(),
                display_name: "Standard Gomoku + RIF Swap2 (15x15)".to_string(),
                version: "fivefold-swap2-v1.0".to_string(),
                board_size: 15,
                win_rule_black: WinRule::ExactlyFive,
                win_rule_white: WinRule::ExactlyFive,
                black_forbidden: ForbiddenRuleSet::None,
                white_forbidden: ForbiddenRuleSet::None,
                opening_protocol: OpeningProtocol::Swap2,
                symmetric_rules: true,
                tournament_claim_mapping: "Maps RIF Gomoku World Championship rules: exactly-five win (overlines neither win nor lose) with full Swap2 3/5-stone color-choice protocol.".to_string(),
                policy_limits: vec![
                    "No full-game root proof exists for balanced Swap2 openings; engine evaluations after Swap2 are tactical/heuristic unless a forced VCF/VCT/DFPN subtree is proved.".to_string(),
                    "Overlines of 6+ stones do not win for either color in this profile.".to_string(),
                ],
            },
            RuleProfileId::RenjuRifDirect => Self {
                id,
                slug: "renju-rif".to_string(),
                display_name: "RIF Renju Rules (Direct Board, 15x15)".to_string(),
                version: "fivefold-renju-rif-2023-direct-v1.0".to_string(),
                board_size: 15,
                win_rule_black: WinRule::ExactlyFive,
                win_rule_white: WinRule::FiveOrMore,
                black_forbidden: ForbiddenRuleSet::RenjuRif,
                white_forbidden: ForbiddenRuleSet::None,
                opening_protocol: OpeningProtocol::Free,
                symmetric_rules: false,
                tournament_claim_mapping: "Maps RIF Renju tactical/foul legality (Black exact-5 precedence, overline, 4x4, recursive 3x3; White 5+ wins) starting from direct alternating play for puzzle and board analysis.".to_string(),
                policy_limits: vec![
                    "Asymmetric rules: Black and White move legality and win conditions differ.".to_string(),
                    "Direct Renju mode skips Soosyrv-8 opening restrictions; use renju-rif-soosyrv8 for full tournament opening progression.".to_string(),
                ],
            },
            RuleProfileId::RenjuRifSoosyrv8 => Self {
                id,
                slug: "renju-rif-soosyrv8".to_string(),
                display_name: "RIF Renju + Soosyrv-8 Opening (15x15)".to_string(),
                version: "fivefold-renju-soosyrv8-v1.0".to_string(),
                board_size: 15,
                win_rule_black: WinRule::ExactlyFive,
                win_rule_white: WinRule::FiveOrMore,
                black_forbidden: ForbiddenRuleSet::RenjuRif,
                white_forbidden: ForbiddenRuleSet::None,
                opening_protocol: OpeningProtocol::Soosyrv8,
                symmetric_rules: false,
                tournament_claim_mapping: "Maps RIF Soosyrv-8 tournament opening (H8 center, 3x3/5x5 opening bounds, two swap opportunities, up to 8 fifth-move proposals) plus RIF Renju asymmetric foul and precedence rules.".to_string(),
                policy_limits: vec![
                    "Soosyrv-8 balances the opening via 5th-move symmetry-filtered proposals; free-opening Renju wins do not transfer to Soosyrv-8.".to_string(),
                    "Symmetry canonicalization during Soosyrv-8 must preserve board center H8 and opening-phase constraints.".to_string(),
                ],
            },
            RuleProfileId::SmallFreestyle5 => Self {
                id,
                slug: "5x5-freestyle".to_string(),
                display_name: "Exact Small Board Freestyle (5x5)".to_string(),
                version: "fivefold-small5-v1.0".to_string(),
                board_size: 5,
                win_rule_black: WinRule::FiveOrMore,
                win_rule_white: WinRule::FiveOrMore,
                black_forbidden: ForbiddenRuleSet::None,
                white_forbidden: ForbiddenRuleSet::None,
                opening_protocol: OpeningProtocol::Free,
                symmetric_rules: true,
                tournament_claim_mapping: "Bounded 5x5 exact-solve benchmark profile for exhaustive small-board oracle verification.".to_string(),
                policy_limits: vec![
                    "5x5 exact game-theoretic results apply solely to 5x5 boards and do not generalize to 15x15.".to_string(),
                ],
            },
            RuleProfileId::SmallFreestyle7 => Self {
                id,
                slug: "7x7-freestyle".to_string(),
                display_name: "Exact Small Board Freestyle (7x7)".to_string(),
                version: "fivefold-small7-v1.0".to_string(),
                board_size: 7,
                win_rule_black: WinRule::FiveOrMore,
                win_rule_white: WinRule::FiveOrMore,
                black_forbidden: ForbiddenRuleSet::None,
                white_forbidden: ForbiddenRuleSet::None,
                opening_protocol: OpeningProtocol::Free,
                symmetric_rules: true,
                tournament_claim_mapping: "Bounded 7x7 exact-solve benchmark profile for DFPN and minimax oracle cross-validation.".to_string(),
                policy_limits: vec![
                    "7x7 exact game-theoretic results apply solely to 7x7 boards.".to_string(),
                ],
            },
            RuleProfileId::SmallFreestyle9 => Self {
                id,
                slug: "9x9-freestyle".to_string(),
                display_name: "Bounded Small Board Freestyle (9x9)".to_string(),
                version: "fivefold-small9-v1.0".to_string(),
                board_size: 9,
                win_rule_black: WinRule::FiveOrMore,
                win_rule_white: WinRule::FiveOrMore,
                black_forbidden: ForbiddenRuleSet::None,
                white_forbidden: ForbiddenRuleSet::None,
                opening_protocol: OpeningProtocol::Free,
                symmetric_rules: true,
                tournament_claim_mapping: "Bounded 9x9 freestyle profile for threat-space and bounded DFPN testing.".to_string(),
                policy_limits: vec![
                    "9x9 freestyle results apply solely to 9x9 freestyle.".to_string(),
                ],
            },
            RuleProfileId::SmallExact5_9 => Self {
                id,
                slug: "9x9-exact5".to_string(),
                display_name: "Bounded Small Board Exactly-Five (9x9)".to_string(),
                version: "fivefold-small9-exact5-v1.0".to_string(),
                board_size: 9,
                win_rule_black: WinRule::ExactlyFive,
                win_rule_white: WinRule::ExactlyFive,
                black_forbidden: ForbiddenRuleSet::None,
                white_forbidden: ForbiddenRuleSet::None,
                opening_protocol: OpeningProtocol::Free,
                symmetric_rules: true,
                tournament_claim_mapping: "Bounded 9x9 exactly-five profile testing overline non-win semantics.".to_string(),
                policy_limits: vec![
                    "9x9 exact-5 results apply solely to 9x9 exact-5.".to_string(),
                ],
            },
        }
    }

    /// Resolves a profile from slug or alias.
    pub fn from_slug(slug: &str) -> Result<Self, CoreError> {
        let normalized = slug.trim().to_ascii_lowercase();
        let id = match normalized.as_str() {
            "freestyle" | "freestyle-15" | "freestyle15" => RuleProfileId::Freestyle15,
            "standard-swap2" | "swap2" | "standard" => RuleProfileId::StandardSwap2,
            "renju-rif" | "renju" | "renju-rif-2023" | "renju-direct" => {
                RuleProfileId::RenjuRifDirect
            }
            "renju-rif-soosyrv8" | "soosyrv8" | "renju-soosyrv8" => {
                RuleProfileId::RenjuRifSoosyrv8
            }
            "5x5-freestyle" | "small-5" | "5x5" => RuleProfileId::SmallFreestyle5,
            "7x7-freestyle" | "small-7" | "7x7" => RuleProfileId::SmallFreestyle7,
            "9x9-freestyle" | "small-9" | "9x9" => RuleProfileId::SmallFreestyle9,
            "9x9-exact5" | "small-9-exact5" => RuleProfileId::SmallExact5_9,
            _ => return Err(CoreError::UnknownProfile(slug.to_string())),
        };
        Ok(Self::from_id(id))
    }

    /// All built-in profiles.
    pub fn all_builtin() -> Vec<Self> {
        [
            RuleProfileId::Freestyle15,
            RuleProfileId::StandardSwap2,
            RuleProfileId::RenjuRifDirect,
            RuleProfileId::RenjuRifSoosyrv8,
            RuleProfileId::SmallFreestyle5,
            RuleProfileId::SmallFreestyle7,
            RuleProfileId::SmallFreestyle9,
            RuleProfileId::SmallExact5_9,
        ]
        .into_iter()
        .map(Self::from_id)
        .collect()
    }

    /// Returns whether this profile applies RIF Renju forbidden-move restrictions to `color`.
    #[inline]
    pub const fn has_forbidden_moves(&self, color: crate::coord::Color) -> bool {
        match color {
            crate::coord::Color::Black => matches!(self.black_forbidden, ForbiddenRuleSet::RenjuRif),
            crate::coord::Color::White => matches!(self.white_forbidden, ForbiddenRuleSet::RenjuRif),
        }
    }

    /// Returns the line-win rule for `color`.
    #[inline]
    pub const fn win_rule_for(&self, color: crate::coord::Color) -> WinRule {
        match color {
            crate::coord::Color::Black => self.win_rule_black,
            crate::coord::Color::White => self.win_rule_white,
        }
    }

    /// Validates that `board_size` is within supported range.
    pub fn validate(&self) -> Result<(), CoreError> {
        if !(5..=19).contains(&self.board_size) {
            return Err(CoreError::InvalidBoardSize(self.board_size));
        }
        Ok(())
    }
}
