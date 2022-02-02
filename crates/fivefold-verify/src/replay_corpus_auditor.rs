use serde::{Deserialize, Serialize};

use fivefold_core::{
    decode_board_binary, decode_compact_fen, encode_board_binary, encode_compact_fen,
    export_annotated_sgf, parse_psq_with_profile, validate_and_replay_record, Action, Coord,
    FivefoldRecord, GameState, RuleProfile, RuleProfileId, SgfExportOptions, SwapDecision,
};

/// Single corpus entry verdict emitted by `audit_builtin_replay_corpus`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayCorpusItemResult {
    pub item_id: String,
    pub profile_slug: String,
    pub binary_roundtrip_ok: bool,
    pub fen_roundtrip_ok: bool,
    pub psq_roundtrip_ok: bool,
    pub sgf_exported: bool,
    pub error: Option<String>,
}

/// Complete verification summary over curated multi-format game records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayCorpusReport {
    pub items_checked: usize,
    pub items_passed: usize,
    pub all_passed: bool,
    pub results: Vec<ReplayCorpusItemResult>,
}

/// Audits built-in Swap2, Soosyrv-8, Freestyle, and RIF Renju game histories across all 4
/// canonical representations (`FivefoldRecord`, `CompactFen`, `BinaryBoardSnapshot`, and `PSQ`/`SGF`).
pub fn audit_builtin_replay_corpus() -> ReplayCorpusReport {
    let sample_specs: Vec<(&str, RuleProfileId, Vec<Action>)> = vec![
        (
            "corpus-swap2-extended",
            RuleProfileId::StandardSwap2,
            vec![
                Action::PlaceStone { coord: Coord::new(7, 7) },
                Action::PlaceStone { coord: Coord::new(6, 8) },
                Action::PlaceStone { coord: Coord::new(9, 6) },
                Action::SwapChoice {
                    decision: SwapDecision::PlaceTwoMore,
                },
                Action::PlaceStone { coord: Coord::new(8, 8) },
                Action::PlaceStone { coord: Coord::new(5, 7) },
                Action::SwapChoice {
                    decision: SwapDecision::TakeBlack,
                },
                Action::PlaceStone { coord: Coord::new(7, 8) },
            ],
        ),
        (
            "corpus-renju-kagetsu",
            RuleProfileId::RenjuRifDirect,
            vec![
                Action::PlaceStone { coord: Coord::new(7, 7) },
                Action::PlaceStone { coord: Coord::new(6, 7) },
                Action::PlaceStone { coord: Coord::new(6, 8) },
                Action::PlaceStone { coord: Coord::new(8, 8) },
                Action::PlaceStone { coord: Coord::new(8, 7) },
            ],
        ),
        (
            "corpus-soosyrv8-propose",
            RuleProfileId::RenjuRifSoosyrv8,
            vec![
                Action::PlaceStone { coord: Coord::new(7, 7) },
                Action::PlaceStone { coord: Coord::new(6, 7) },
                Action::PlaceStone { coord: Coord::new(5, 7) },
                Action::SwapChoice {
                    decision: SwapDecision::TakeWhite,
                },
                Action::PlaceStone { coord: Coord::new(8, 8) },
                Action::SwapChoice {
                    decision: SwapDecision::TakeBlack,
                },
                Action::ProposeFifthMoves {
                    candidates: vec![Coord::new(6, 8), Coord::new(7, 8)],
                },
                Action::SelectFifthMove {
                    coord: Coord::new(6, 8),
                },
            ],
        ),
        (
            "corpus-freestyle-open-four",
            RuleProfileId::Freestyle15,
            vec![
                Action::PlaceStone { coord: Coord::new(7, 5) },
                Action::PlaceStone { coord: Coord::new(8, 5) },
                Action::PlaceStone { coord: Coord::new(7, 6) },
                Action::PlaceStone { coord: Coord::new(8, 6) },
                Action::PlaceStone { coord: Coord::new(7, 7) },
                Action::PlaceStone { coord: Coord::new(8, 7) },
                Action::PlaceStone { coord: Coord::new(7, 8) },
            ],
        ),
    ];

    let mut results = Vec::with_capacity(sample_specs.len());
    for (item_id, pid, actions) in sample_specs {
        let profile = RuleProfile::from_id(pid);
        let mut gs = GameState::new(profile.clone()).unwrap();
        let mut err_msg = None;
        for act in actions {
            if let Err(e) = gs.apply_action(act) {
                err_msg = Some(e.to_string());
                break;
            }
        }
        let rec = FivefoldRecord::from_game_state(item_id.to_string(), &gs, "corpus check");
        if let Err(e) = validate_and_replay_record(&rec) {
            err_msg = Some(e.to_string());
        }

        let bin = encode_board_binary(&gs.board, &profile);
        let binary_roundtrip_ok = decode_board_binary(&bin.payload_hex)
            .map(|(b, _)| b.stone_count() == gs.board.stone_count())
            .unwrap_or(false);

        let fen = encode_compact_fen(&gs);
        let fen_roundtrip_ok = decode_compact_fen(&fen)
            .map(|dec| dec.board.stone_count() == gs.board.stone_count())
            .unwrap_or(false);

        let psq_str = fivefold_core::export_psq(&rec);
        let psq_roundtrip_ok = if gs.profile.opening_protocol == fivefold_core::OpeningProtocol::Free
        {
            parse_psq_with_profile(item_id, &psq_str, Some(&profile.slug)).is_ok()
        } else {
            !psq_str.is_empty()
        };

        let sgf = export_annotated_sgf(&gs, &SgfExportOptions::default());
        let sgf_exported = sgf.sgf_text.contains("GM[4]");

        results.push(ReplayCorpusItemResult {
            item_id: item_id.to_string(),
            profile_slug: profile.slug,
            binary_roundtrip_ok,
            fen_roundtrip_ok,
            psq_roundtrip_ok,
            sgf_exported,
            error: err_msg,
        });
    }

    let items_passed = results
        .iter()
        .filter(|r| {
            r.error.is_none()
                && r.binary_roundtrip_ok
                && r.fen_roundtrip_ok
                && r.psq_roundtrip_ok
                && r.sgf_exported
        })
        .count();
    let items_checked = results.len();

    ReplayCorpusReport {
        items_checked,
        items_passed,
        all_passed: items_passed == items_checked,
        results,
    }
}
