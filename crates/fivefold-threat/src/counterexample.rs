use serde::{Deserialize, Serialize};

use fivefold_core::{Board, Color, Coord, RuleProfile, RuleProfileId};

use crate::certificate::{ProofCertificate, ProofStatus};
use crate::vcf::{solve_vcf, VcfLimits};
use crate::vct::{solve_vct, VctLimits};

/// A documented, reproducible case where identical stones yield opposite outcomes across rule profiles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleCounterexampleCase {
    pub case_id: String,
    pub title: String,
    pub summary: String,
    pub attacker: Color,
    pub stones: Vec<(Coord, Color)>,
    pub freestyle_status: ProofStatus,
    pub exact5_status: ProofStatus,
    pub renju_status: ProofStatus,
    pub certificates: Vec<ProofCertificate>,
}

/// Evaluates the built-in suite of rule-sensitive counterexamples across `freestyle`,
/// `standard-swap2` (exact-5), and `renju-rif`, proving where outcomes diverge by rule profile.
pub fn evaluate_counterexample_suite() -> Vec<RuleCounterexampleCase> {
    let free = RuleProfile::from_id(RuleProfileId::Freestyle15);
    let exact5 = RuleProfile::from_id(RuleProfileId::StandardSwap2);
    let renju = RuleProfile::from_id(RuleProfileId::RenjuRifDirect);

    let mut cases = Vec::new();

    // Case 1: Overline 6-in-a-row gap: Black wins in Freestyle, non-win in Exact-5, Forbidden foul in Renju.
    let overline_stones = vec![
        (Coord::new(7, 4), Color::Black),
        (Coord::new(7, 5), Color::Black),
        (Coord::new(7, 6), Color::Black),
        (Coord::new(7, 8), Color::Black),
        (Coord::new(7, 9), Color::Black),
        (Coord::new(2, 2), Color::White),
        (Coord::new(12, 12), Color::White),
    ];
    cases.push(eval_case_vcf(
        "cx-overline-divergence",
        "Overline Gap: Win (Freestyle) vs Non-Win (Exact-5) vs Forbidden Foul (Renju)",
        "Placing H8 completes 6 contiguous Black stones. Freestyle wins immediately; Exact-5 ignores overlines; RIF Renju forbids Black overlines.",
        Color::Black,
        &overline_stones,
        &free,
        &exact5,
        &renju,
    ));

    // Case 2: Black 3x3 double-three fork: VCT wins in Freestyle & Exact-5, illegal in Renju.
    let d3_stones = vec![
        (Coord::new(7, 5), Color::Black),
        (Coord::new(7, 6), Color::Black),
        (Coord::new(5, 5), Color::Black),
        (Coord::new(6, 6), Color::Black),
        (Coord::new(2, 2), Color::White),
        (Coord::new(12, 12), Color::White),
    ];
    cases.push(eval_case_vct(
        "cx-double-three-divergence",
        "Double-Three Fork: VCT Win (Freestyle/Exact-5) vs Forbidden 3x3 (Renju)",
        "Black playing I8 forms two intersecting open threes. Legal winning VCT in Gomoku profiles, prohibited 3x3 in RIF Renju.",
        Color::Black,
        &d3_stones,
        &free,
        &exact5,
        &renju,
    ));

    // Case 3: Renju foul-defense trap: White wins in Renju because Black's unique block is 3x3;
    // Freestyle and Exact-5 allow Black to legally defend.
    let trap_stones = vec![
        (Coord::new(7, 4), Color::Black),
        (Coord::new(7, 5), Color::White),
        (Coord::new(7, 6), Color::White),
        (Coord::new(7, 7), Color::White),
        (Coord::new(5, 9), Color::Black),
        (Coord::new(6, 9), Color::Black),
        (Coord::new(8, 10), Color::Black),
        (Coord::new(9, 11), Color::Black),
    ];
    cases.push(eval_case_vcf(
        "cx-foul-defense-trap",
        "Renju Foul-Defense Trap: White VCF Win (Renju Only) vs Defensible (Gomoku)",
        "White ClosedFour at I8 forces Black onto J8. Legal block in Freestyle/Exact-5, forbidden 3x3 foul loss for Black in RIF Renju.",
        Color::White,
        &trap_stones,
        &free,
        &exact5,
        &renju,
    ));

    cases
}

#[allow(clippy::too_many_arguments)]
fn eval_case_vcf(
    case_id: &str,
    title: &str,
    summary: &str,
    attacker: Color,
    stones: &[(Coord, Color)],
    free: &RuleProfile,
    exact5: &RuleProfile,
    renju: &RuleProfile,
) -> RuleCounterexampleCase {
    let mut certs = Vec::new();
    for (tag, prof, op) in [
        ("freestyle", free, "free"),
        ("exact5", exact5, "swap2"),
        ("renju", renju, "free"),
    ] {
        let mut b = Board::for_profile(prof).unwrap();
        for &(c, col) in stones {
            b.place_stone(c, col).unwrap();
        }
        certs.push(solve_vcf(
            format!("{case_id}-{tag}"),
            &mut b,
            prof,
            op,
            attacker,
            VcfLimits {
                max_depth: 6,
                max_nodes: 10_000,
                time_limit_ms: 800,
            },
        ));
    }
    RuleCounterexampleCase {
        case_id: case_id.to_string(),
        title: title.to_string(),
        summary: summary.to_string(),
        attacker,
        stones: stones.to_vec(),
        freestyle_status: certs[0].status.clone(),
        exact5_status: certs[1].status.clone(),
        renju_status: certs[2].status.clone(),
        certificates: certs,
    }
}

#[allow(clippy::too_many_arguments)]
fn eval_case_vct(
    case_id: &str,
    title: &str,
    summary: &str,
    attacker: Color,
    stones: &[(Coord, Color)],
    free: &RuleProfile,
    exact5: &RuleProfile,
    renju: &RuleProfile,
) -> RuleCounterexampleCase {
    let mut certs = Vec::new();
    for (tag, prof, op) in [
        ("freestyle", free, "free"),
        ("exact5", exact5, "swap2"),
        ("renju", renju, "free"),
    ] {
        let mut b = Board::for_profile(prof).unwrap();
        for &(c, col) in stones {
            b.place_stone(c, col).unwrap();
        }
        certs.push(solve_vct(
            format!("{case_id}-{tag}"),
            &mut b,
            prof,
            op,
            attacker,
            VctLimits {
                max_depth: 5,
                max_nodes: 15_000,
                time_limit_ms: 800,
                vcf_leaf_depth: 6,
            },
        ));
    }
    RuleCounterexampleCase {
        case_id: case_id.to_string(),
        title: title.to_string(),
        summary: summary.to_string(),
        attacker,
        stones: stones.to_vec(),
        freestyle_status: certs[0].status.clone(),
        exact5_status: certs[1].status.clone(),
        renju_status: certs[2].status.clone(),
        certificates: certs,
    }
}
