use serde::{Deserialize, Serialize};

use fivefold_core_helpers::place_list;
use crate::board::Board;
use crate::coord::{Color, Coord};
use crate::profile::{RuleProfile, RuleProfileId};
use crate::renju::{evaluate_black_move_renju, FoulKind};

mod fivefold_core_helpers {
    use crate::board::Board;
    use crate::coord::{Color, Coord};
    use crate::error::CoreError;

    pub fn place_list(board: &mut Board, stones: &[(u8, u8, Color)]) -> Result<(), CoreError> {
        for &(r, c, col) in stones {
            board.place_stone(Coord::new(r, c), col)?;
        }
        Ok(())
    }
}

/// Official Renju rule edge-case fixture used for instruction, audit, and cross-validation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenjuCurriculumCase {
    pub id: String,
    pub title: String,
    pub stones: Vec<(Coord, Color)>,
    pub probe: Coord,
    pub expected_black_legal: bool,
    pub expected_foul: Option<FoulKind>,
    pub expected_exact_five_win: bool,
    pub expected_win_precedence_override: bool,
    pub rule_citation: String,
}

/// Result of auditing all built-in Renju curriculum fixtures against `evaluate_black_move_renju`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CurriculumVerificationSummary {
    pub total_cases: usize,
    pub passed_cases: usize,
    pub failures: Vec<String>,
}

fn c(r: u8, col: u8) -> Coord {
    Coord::new(r, col)
}

/// Returns a rich library of official RIF Renju rule edge cases covering overlines, double-fours,
/// recursive real vs apparent double-threes, and exact-5 win precedence overrides.
pub fn builtin_renju_curriculum() -> Vec<RenjuCurriculumCase> {
    vec![
        RenjuCurriculumCase {
            id: "rif-curr-01-exact5-straight".to_string(),
            title: "Clean Exact Five Legal Win".to_string(),
            stones: vec![
                (c(7, 4), Color::Black),
                (c(7, 5), Color::Black),
                (c(7, 6), Color::Black),
                (c(7, 8), Color::Black),
            ],
            probe: c(7, 7),
            expected_black_legal: true,
            expected_foul: None,
            expected_exact_five_win: true,
            expected_win_precedence_override: false,
            rule_citation: "RIF Art. 9.1: Unbroken 5 stones wins immediately for Black.".to_string(),
        },
        RenjuCurriculumCase {
            id: "rif-curr-02-overline-6".to_string(),
            title: "Direct Horizontal Six-Stone Overline Foul".to_string(),
            stones: vec![
                (c(7, 4), Color::Black),
                (c(7, 5), Color::Black),
                (c(7, 6), Color::Black),
                (c(7, 8), Color::Black),
                (c(7, 9), Color::Black),
            ],
            probe: c(7, 7),
            expected_black_legal: false,
            expected_foul: Some(FoulKind::Overline),
            expected_exact_five_win: false,
            expected_win_precedence_override: false,
            rule_citation: "RIF Art. 9.3: Black six or more in a row without simultaneous exact-5 is forbidden (overline).".to_string(),
        },
        RenjuCurriculumCase {
            id: "rif-curr-03-overline-7".to_string(),
            title: "Diagonal Seven-Stone Overline Foul".to_string(),
            stones: vec![
                (c(4, 4), Color::Black),
                (c(5, 5), Color::Black),
                (c(6, 6), Color::Black),
                (c(8, 8), Color::Black),
                (c(9, 9), Color::Black),
                (c(10, 10), Color::Black),
            ],
            probe: c(7, 7),
            expected_black_legal: false,
            expected_foul: Some(FoulKind::Overline),
            expected_exact_five_win: false,
            expected_win_precedence_override: false,
            rule_citation: "RIF Art. 9.3: Any length >= 6 is overline for Black.".to_string(),
        },
        RenjuCurriculumCase {
            id: "rif-curr-04-cross-4x4".to_string(),
            title: "Cross Double-Four (Horizontal + Vertical) Foul".to_string(),
            stones: vec![
                (c(7, 4), Color::Black),
                (c(7, 5), Color::Black),
                (c(7, 6), Color::Black),
                (c(4, 7), Color::Black),
                (c(5, 7), Color::Black),
                (c(6, 7), Color::Black),
            ],
            probe: c(7, 7),
            expected_black_legal: false,
            expected_foul: Some(FoulKind::DoubleFour),
            expected_exact_five_win: false,
            expected_win_precedence_override: false,
            rule_citation: "RIF Art. 9.3: Two fours formed simultaneously on intersecting axes is a 4x4 foul.".to_string(),
        },
        RenjuCurriculumCase {
            id: "rif-curr-05-inline-4x4".to_string(),
            title: "Single-Line Double-Four (XXX.[X].XXX Bridge) Foul".to_string(),
            stones: vec![
                (c(7, 2), Color::Black),
                (c(7, 3), Color::Black),
                (c(7, 4), Color::Black),
                (c(7, 8), Color::Black),
                (c(7, 9), Color::Black),
                (c(7, 10), Color::Black),
            ],
            probe: c(7, 6),
            expected_black_legal: false,
            expected_foul: Some(FoulKind::DoubleFour),
            expected_exact_five_win: false,
            expected_win_precedence_override: false,
            rule_citation: "RIF Art. 9.3: Two disjoint 5-completions along a single axis constitute an inline 4x4 foul.".to_string(),
        },
        RenjuCurriculumCase {
            id: "rif-curr-06-real-3x3-open".to_string(),
            title: "Clean Cross Double-Three Foul".to_string(),
            stones: vec![
                (c(7, 5), Color::Black),
                (c(7, 6), Color::Black),
                (c(5, 7), Color::Black),
                (c(6, 7), Color::Black),
            ],
            probe: c(7, 7),
            expected_black_legal: false,
            expected_foul: Some(FoulKind::DoubleThree),
            expected_exact_five_win: false,
            expected_win_precedence_override: false,
            rule_citation: "RIF Art. 9.3: Two open threes that can both legally promote to straight-fours constitute a 3x3 foul.".to_string(),
        },
        RenjuCurriculumCase {
            id: "rif-curr-07-real-3x3-broken".to_string(),
            title: "Broken-Three + Contiguous-Three Cross Foul".to_string(),
            stones: vec![
                (c(7, 4), Color::Black),
                (c(7, 6), Color::Black),
                (c(5, 7), Color::Black),
                (c(6, 7), Color::Black),
            ],
            probe: c(7, 7),
            expected_black_legal: false,
            expected_foul: Some(FoulKind::DoubleThree),
            expected_exact_five_win: false,
            expected_win_precedence_override: false,
            rule_citation: "RIF Art. 9.2: Both contiguous and gapped (.X.XX.) threes count toward 3x3 if legally promotable.".to_string(),
        },
        RenjuCurriculumCase {
            id: "rif-curr-08-4x3-legal".to_string(),
            title: "Four-Three Fork Is Legal for Black".to_string(),
            stones: vec![
                (c(7, 4), Color::Black),
                (c(7, 5), Color::Black),
                (c(7, 6), Color::Black),
                (c(5, 7), Color::Black),
                (c(6, 7), Color::Black),
            ],
            probe: c(7, 7),
            expected_black_legal: true,
            expected_foul: None,
            expected_exact_five_win: false,
            expected_win_precedence_override: false,
            rule_citation: "RIF Art. 9: 4x3 is Black's signature winning weapon and is legal unless another foul occurs.".to_string(),
        },
        RenjuCurriculumCase {
            id: "rif-curr-09-win-overrides-4x4".to_string(),
            title: "Exact-5 Overrides Simultaneous Double-Four".to_string(),
            stones: vec![
                // Horizontal exact-5 through H8: F8,G8,[H8],I8,J8
                (c(7, 5), Color::Black),
                (c(7, 6), Color::Black),
                (c(7, 8), Color::Black),
                (c(7, 9), Color::Black),
                // Vertical 4 + diagonal 4 through H8
                (c(4, 7), Color::Black),
                (c(5, 7), Color::Black),
                (c(6, 7), Color::Black),
                (c(4, 4), Color::Black),
                (c(5, 5), Color::Black),
                (c(6, 6), Color::Black),
            ],
            probe: c(7, 7),
            expected_black_legal: true,
            expected_foul: None,
            expected_exact_five_win: true,
            expected_win_precedence_override: true,
            rule_citation: "RIF Art. 9.1 precedence: Exact-5 wins immediately even if other axes form 4x4.".to_string(),
        },
        RenjuCurriculumCase {
            id: "rif-curr-10-win-overrides-overline".to_string(),
            title: "Exact-5 Vertical Overrides Horizontal Overline".to_string(),
            stones: vec![
                // Vertical exact-5: H5..H9 via H8=(7,7): (5,7),(6,7),(8,7),(9,7)
                (c(5, 7), Color::Black),
                (c(6, 7), Color::Black),
                (c(8, 7), Color::Black),
                (c(9, 7), Color::Black),
                // Horizontal overline through H8: (7,4),(7,5),(7,6),(7,8),(7,9)
                (c(7, 4), Color::Black),
                (c(7, 5), Color::Black),
                (c(7, 6), Color::Black),
                (c(7, 8), Color::Black),
                (c(7, 9), Color::Black),
            ],
            probe: c(7, 7),
            expected_black_legal: true,
            expected_foul: None,
            expected_exact_five_win: true,
            expected_win_precedence_override: true,
            rule_citation: "RIF Art. 9.1 precedence: Exact-5 on one axis overrides an overline on another axis.".to_string(),
        },
        RenjuCurriculumCase {
            id: "rif-curr-11-edge-blocked-not-3".to_string(),
            title: "Edge-Blocked Three Cannot Form Straight-Four (Legal Double Apparent Three)".to_string(),
            stones: vec![
                // Horizontal open-looking pair near edge (row 7, col 1..2 with probe at col 3 -> blocked by col 0 White)
                (c(7, 0), Color::White),
                (c(7, 1), Color::Black),
                (c(7, 2), Color::Black),
                // Vertical open three through (7,3): (5,3),(6,3)
                (c(5, 3), Color::Black),
                (c(6, 3), Color::Black),
            ],
            probe: c(7, 3),
            expected_black_legal: true,
            expected_foul: None,
            expected_exact_five_win: false,
            expected_win_precedence_override: false,
            rule_citation: "RIF Art. 9.2: A three blocked at one end cannot promote to a straight four.".to_string(),
        },
        RenjuCurriculumCase {
            id: "rif-curr-12-apparent-3-via-4x4".to_string(),
            title: "Apparent 3x3 Where Promotion Hits Vertical Double-Four Is Legal".to_string(),
            stones: vec![
                // Vertical open three at (7,7): (5,7),(6,7)
                (c(5, 7), Color::Black),
                (c(6, 7), Color::Black),
                // Horizontal 3 through (7,7): (7,5),(7,6) with promotion at (7,4) or (7,8) blocked by 4x4 on col 4 & col 8!
                (c(7, 5), Color::Black),
                (c(7, 6), Color::Black),
                // Col 4 horizontal & vertical stones making (7,4) a 4x4 if played
                (c(4, 4), Color::Black),
                (c(5, 4), Color::Black),
                (c(6, 4), Color::Black),
                (c(7, 1), Color::Black),
                (c(7, 2), Color::Black),
                // Block right promotion (7,8) with White at (7,9) or make (7,8) a foul via White stone at (7,9)?
                // Putting White at (7,9) still leaves straight-4 at (7,4)..(7,7) ONLY if (7,4) were legal; since (7,4) is 4x4 and (7,8) has (7,9) White, NEITHER straight-4 is legal!
                (c(7, 9), Color::White),
            ],
            probe: c(7, 7),
            expected_black_legal: true,
            expected_foul: None,
            expected_exact_five_win: false,
            expected_win_precedence_override: false,
            rule_citation: "RIF Art. 9.2 recursive rule: If every straight-four promotion of one three is itself forbidden (here 4x4), it is false/apparent.".to_string(),
        },
        RenjuCurriculumCase {
            id: "rif-curr-13-apparent-3-via-overline".to_string(),
            title: "Apparent 3x3 Blocked by Outer Black Overline Trap Is Legal".to_string(),
            stones: vec![
                // Horizontal stones around H8=(7,7): (7,5),(7,6). Left end blocked by White at (7,3),
                // right extension at (7,8) connects into (7,9) which touches (7,10),(7,11) making 7 in a row (overline)!
                (c(7, 3), Color::White),
                (c(7, 5), Color::Black),
                (c(7, 6), Color::Black),
                (c(7, 10), Color::Black),
                (c(7, 11), Color::Black),
                // Vertical real open three at H8
                (c(5, 7), Color::Black),
                (c(6, 7), Color::Black),
            ],
            probe: c(7, 7),
            expected_black_legal: true,
            expected_foul: None,
            expected_exact_five_win: false,
            expected_win_precedence_override: false,
            rule_citation: "RIF Art. 9.2: Promotion square creating 6+ stones cannot form a straight-four.".to_string(),
        },
        RenjuCurriculumCase {
            id: "rif-curr-14-recursive-deep-3x3".to_string(),
            title: "Recursive Two-Level Double-Three Evaluation".to_string(),
            stones: vec![
                // Horizontal three at H8: (7,6),(7,8); (7,5) legal if no 3x3 at (7,5); (7,9) blocked by White
                (c(7, 6), Color::Black),
                (c(7, 8), Color::Black),
                (c(7, 10), Color::White),
                // Vertical three at (7,5): makes (7,5) a 3x3 with col 5!
                (c(5, 5), Color::Black),
                (c(6, 5), Color::Black),
                // Diagonal three through (7,5)? Add diagonal at (9,7)? Wait: (8,6),(9,7) makes diag at (7,5) -> no, col 5 + row 7 at (7,5) IS 3x3 if row 7 had open 3 -> at (7,5), row 7 would have FOUR (.X.XXX -> wait (7,5)(7,6)(7,7)(7,8) is 4!), so (7,5) makes SF Horizontally!
                // Wait: then if (7,5) makes SF horizontally AND closed-4/open-3 vertically, 4x3 is LEGAL at (7,5)! So Horizontal IS real!
                // Combined with vertical open three at H8: (5,7),(6,7) -> H8 becomes a real 3x3!
                (c(5, 7), Color::Black),
                (c(6, 7), Color::Black),
            ],
            probe: c(7, 7),
            expected_black_legal: false,
            expected_foul: Some(FoulKind::DoubleThree),
            expected_exact_five_win: false,
            expected_win_precedence_override: false,
            rule_citation: "RIF Art. 9.2: Promotion forming 4x3 at the next step IS legal, confirming the underlying three is real.".to_string(),
        },
        RenjuCurriculumCase {
            id: "rif-curr-15-triple-three-forbidden".to_string(),
            title: "Triple Open Three (3x3x3) Is Forbidden Double-Three".to_string(),
            stones: vec![
                (c(7, 5), Color::Black),
                (c(7, 6), Color::Black),
                (c(5, 7), Color::Black),
                (c(6, 7), Color::Black),
                (c(5, 5), Color::Black),
                (c(6, 6), Color::Black),
            ],
            probe: c(7, 7),
            expected_black_legal: false,
            expected_foul: Some(FoulKind::DoubleThree),
            expected_exact_five_win: false,
            expected_win_precedence_override: false,
            rule_citation: "RIF Art. 9.3: Three simultaneous real open threes triggers DoubleThree.".to_string(),
        },
        RenjuCurriculumCase {
            id: "rif-curr-16-4x4x4-triple-four".to_string(),
            title: "Triple Four Cross Is Forbidden Double-Four".to_string(),
            stones: vec![
                (c(7, 4), Color::Black),
                (c(7, 5), Color::Black),
                (c(7, 6), Color::Black),
                (c(4, 7), Color::Black),
                (c(5, 7), Color::Black),
                (c(6, 7), Color::Black),
                (c(4, 4), Color::Black),
                (c(5, 5), Color::Black),
                (c(6, 6), Color::Black),
            ],
            probe: c(7, 7),
            expected_black_legal: false,
            expected_foul: Some(FoulKind::DoubleFour),
            expected_exact_five_win: false,
            expected_win_precedence_override: false,
            rule_citation: "RIF Art. 9.3: Any count >= 2 of fours is DoubleFour unless exact-5 is formed.".to_string(),
        },
    ]
}

/// Evaluates every case in `builtin_renju_curriculum()` against `evaluate_black_move_renju`.
pub fn verify_all_renju_curriculum_cases() -> CurriculumVerificationSummary {
    let cases = builtin_renju_curriculum();
    let profile = RuleProfile::from_id(RuleProfileId::RenjuRifDirect);
    let mut failures = Vec::new();
    let mut passed_cases = 0usize;

    for tc in &cases {
        let mut board = match Board::for_profile(&profile) {
            Ok(b) => b,
            Err(e) => {
                failures.push(format!("{}: board init error: {e}", tc.id));
                continue;
            }
        };
        let raw: Vec<(u8, u8, Color)> = tc
            .stones
            .iter()
            .map(|&(coord, color)| (coord.row, coord.col, color))
            .collect();
        if let Err(e) = place_list(&mut board, &raw) {
            failures.push(format!("{}: setup failed: {e}", tc.id));
            continue;
        }
        let eval = evaluate_black_move_renju(&mut board, tc.probe);
        if eval.is_legal != tc.expected_black_legal
            || eval.foul != tc.expected_foul
            || eval.is_exact_five_win != tc.expected_exact_five_win
            || eval.win_precedence_override != tc.expected_win_precedence_override
        {
            failures.push(format!(
                "{}: expected (legal={}, foul={:?}, five={}, override={}), got (legal={}, foul={:?}, five={}, override={})",
                tc.id,
                tc.expected_black_legal,
                tc.expected_foul,
                tc.expected_exact_five_win,
                tc.expected_win_precedence_override,
                eval.is_legal,
                eval.foul,
                eval.is_exact_five_win,
                eval.win_precedence_override
            ));
        } else {
            passed_cases += 1;
        }
    }

    CurriculumVerificationSummary {
        total_cases: cases.len(),
        passed_cases,
        failures,
    }
}
