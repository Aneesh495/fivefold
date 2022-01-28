use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Color, Coord, RuleProfile};

use crate::threat::{analyze_threats, ThreatCategory, ThreatInstance};

/// Explained dependency link connecting an activating threat to the higher-order threat it unlocks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplainedThreatLink {
    pub prerequisite_square: Coord,
    pub prerequisite_algebraic: String,
    pub prerequisite_kind: ThreatCategory,
    pub unlocked_square: Coord,
    pub unlocked_algebraic: String,
    pub unlocked_kind: ThreatCategory,
    pub bridge_squares: Vec<Coord>,
    pub explanation: String,
}

/// Full natural-language + structured tactical chain report for a board position.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TacticalChainReport {
    pub attacker: Color,
    pub active_threats: Vec<ThreatInstance>,
    pub chains: Vec<ExplainedThreatLink>,
    pub top_defensive_intersections: Vec<Coord>,
    pub markdown_summary: String,
}

/// Analyzes `board` for `attacker` under `profile` and builds human-readable explanations of how
/// Gain, Cost, and Rest squares link into multi-move tactical plans and defense intersections.
pub fn explain_tactical_chains(
    board: &mut Board,
    profile: &RuleProfile,
    attacker: Color,
    max_links: usize,
) -> TacticalChainReport {
    let n = board.size();
    let ta = analyze_threats(board, profile, attacker);
    let mut chains = Vec::new();

    for dep in &ta.dependencies {
        if dep.has_conflict {
            continue;
        }
        let pre = ta
            .attacker_threats
            .iter()
            .find(|t| t.gain_square == dep.prerequisite_gain);
        let post = ta
            .attacker_threats
            .iter()
            .find(|t| t.gain_square == dep.dependent_gain);
        let (Some(pre_t), Some(post_t)) = (pre, post) else {
            continue;
        };
        let p_alg = pre_t.gain_square.to_algebraic(n);
        let d_alg = post_t.gain_square.to_algebraic(n);
        let shared_alg: Vec<String> = dep
            .shared_squares
            .iter()
            .map(|c| c.to_algebraic(n))
            .collect();
        let text = format!(
            "{:?} at {p_alg} supplies cell(s) [{}] that elevate {d_alg} ({:?})",
            pre_t.category,
            shared_alg.join(", "),
            post_t.category
        );
        chains.push(ExplainedThreatLink {
            prerequisite_square: pre_t.gain_square,
            prerequisite_algebraic: p_alg,
            prerequisite_kind: pre_t.category,
            unlocked_square: post_t.gain_square,
            unlocked_algebraic: d_alg,
            unlocked_kind: post_t.category,
            bridge_squares: dep.shared_squares.clone(),
            explanation: text,
        });
        if max_links > 0 && chains.len() >= max_links {
            break;
        }
    }

    let top_defs: Vec<Coord> = ta
        .overlapping_defenses
        .iter()
        .filter(|d| d.is_legal_for_defender)
        .take(6)
        .map(|d| d.coord)
        .collect();

    let mut md = String::new();
    md.push_str(&format!(
        "## Tactical Threat Chains for {:?} ({})\n\n",
        attacker, profile.slug
    ));
    md.push_str(&format!(
        "- Active threats: {} | Chain links: {} | Top overlap defenses: {}\n",
        ta.attacker_threats.len(),
        chains.len(),
        top_defs.len()
    ));
    for link in &chains {
        md.push_str(&format!("- {}\n", link.explanation));
    }

    TacticalChainReport {
        attacker,
        active_threats: ta.attacker_threats,
        chains,
        top_defensive_intersections: top_defs,
        markdown_summary: md,
    }
}
