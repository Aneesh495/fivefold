use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};

use fivefold_core::{
    audit_renju_board, builtin_opening_book, classify_rif_three_stone_opening,
    compare_profile_legality_on_board, decode_compact_fen, detect_board_motifs,
    encode_compact_fen, format_algebraic_history, lookup_opening_book, rif_26_openings,
    BoardGeometry, BoardWindowStats, Color, DetectedMotif, OpeningBookEntry, OpeningPhase,
    ProfileDivergenceSummary, RenjuBoardAudit, RifOpeningEntry, RifOpeningMatch, RuleProfile,
    ZOBRIST,
};
use fivefold_eval::{evaluate_shape_and_foul_pressure, ShapeAndFoulMetrics};
use fivefold_search::{
    evaluate_swap_decision, rank_soosyrv_fifth_proposals, search_multi_pv, EvalMode, MultiPvLine,
    RankedFifthProposal, SearchLimits, SwapEvaluationReport,
};
use fivefold_threat::{
    analyze_defensive_refutations, evaluate_counterexample_suite, export_proof_dag_dot,
    DefenseRefutationEntry, ProofCertificate, RuleCounterexampleCase,
};

use crate::dto::{EngineEvalKind, ErrorResponse, GameSnapshot, SessionMode};
use crate::sessions::{build_snapshot, AppState, GameSession};

type ApiResult<T> = Result<Json<T>, (StatusCode, Json<ErrorResponse>)>;

fn err_resp(status: StatusCode, code: &str, error: String) -> (StatusCode, Json<ErrorResponse>) {
    (
        status,
        Json(ErrorResponse {
            error,
            code: code.to_string(),
            explanation: None,
        }),
    )
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveBoardCompareResponse {
    pub profile_slug: String,
    pub divergence: ProfileDivergenceSummary,
    pub renju_audit: RenjuBoardAudit,
    pub window_stats: BoardWindowStats,
    pub shape_metrics: ShapeAndFoulMetrics,
    pub rif_opening_match: Option<RifOpeningMatch>,
    pub compact_fen: String,
    pub algebraic_history: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwapAdvisorResponse {
    pub swap_report: Option<SwapEvaluationReport>,
    pub soosyrv_proposals: Vec<RankedFifthProposal>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FromFenRequest {
    pub fen: String,
    pub mode: Option<SessionMode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FenExportResponse {
    pub compact_fen: String,
    pub algebraic_history: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProofDotRequest {
    pub certificate: ProofCertificate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofDotResponse {
    pub dot: String,
}

pub async fn get_counterexamples() -> Json<Vec<RuleCounterexampleCase>> {
    Json(evaluate_counterexample_suite())
}

pub async fn get_rif26_openings() -> Json<Vec<RifOpeningEntry>> {
    Json(rif_26_openings())
}

pub async fn compare_live_board(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> ApiResult<LiveBoardCompareResponse> {
    let mut map = state.sessions.write().unwrap();
    let sess = map
        .get_mut(&id)
        .ok_or_else(|| err_resp(StatusCode::NOT_FOUND, "not_found", format!("unknown game '{id}'")))?;

    let to_move = sess.state.to_move_color.unwrap_or(Color::Black);
    let divergence = compare_profile_legality_on_board(&mut sess.state.board);
    let renju_audit = audit_renju_board(&mut sess.state.board, &sess.state.profile);
    let geom = BoardGeometry::for_size(sess.state.profile.board_size);
    let window_stats = geom.analyze_windows(
        &sess.state.board,
        sess.state.profile.win_rule_black,
        sess.state.profile.win_rule_white,
    );
    let shape_metrics =
        evaluate_shape_and_foul_pressure(&mut sess.state.board, &sess.state.profile, to_move);
    let rif_opening_match = classify_rif_three_stone_opening(&sess.state.board);
    let compact_fen = encode_compact_fen(&sess.state);
    let algebraic_history = format_algebraic_history(&sess.state);

    Ok(Json(LiveBoardCompareResponse {
        profile_slug: sess.state.profile.slug.clone(),
        divergence,
        renju_audit,
        window_stats,
        shape_metrics,
        rif_opening_match,
        compact_fen,
        algebraic_history,
    }))
}

pub async fn evaluate_live_swap(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> ApiResult<SwapAdvisorResponse> {
    let mut map = state.sessions.write().unwrap();
    let sess = map
        .get_mut(&id)
        .ok_or_else(|| err_resp(StatusCode::NOT_FOUND, "not_found", format!("unknown game '{id}'")))?;

    let swap_report = if matches!(
        sess.state.phase,
        OpeningPhase::Swap2FirstChoice
            | OpeningPhase::Swap2SecondChoice
            | OpeningPhase::SoosyrvSwap1
            | OpeningPhase::SoosyrvSwap2
    ) {
        Some(evaluate_swap_decision(
            &mut sess.state,
            EvalMode::ClassicalOnly,
            SearchLimits {
                max_depth: 2,
                max_nodes: 2_500,
                time_limit_ms: 150,
                candidate_cap: 12,
            },
        ))
    } else {
        None
    };

    let soosyrv_proposals = if matches!(sess.state.phase, OpeningPhase::SoosyrvPropose5) {
        rank_soosyrv_fifth_proposals(&mut sess.state, EvalMode::ClassicalOnly, 6)
    } else {
        Vec::new()
    };

    Ok(Json(SwapAdvisorResponse {
        swap_report,
        soosyrv_proposals,
    }))
}

pub async fn export_fen(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> ApiResult<FenExportResponse> {
    let map = state.sessions.read().unwrap();
    let sess = map
        .get(&id)
        .ok_or_else(|| err_resp(StatusCode::NOT_FOUND, "not_found", format!("unknown game '{id}'")))?;
    Ok(Json(FenExportResponse {
        compact_fen: encode_compact_fen(&sess.state),
        algebraic_history: format_algebraic_history(&sess.state),
    }))
}

pub async fn create_from_fen(
    State(state): State<AppState>,
    Json(req): Json<FromFenRequest>,
) -> ApiResult<GameSnapshot> {
    let gs = decode_compact_fen(&req.fen)
        .map_err(|e| err_resp(StatusCode::BAD_REQUEST, "invalid_fen", e.to_string()))?;
    let id_num = state.next_id.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let id = format!("game-{id_num:04}");
    let root_z = ZOBRIST.hash_state(&gs).to_hex();
    let mut sess = GameSession {
        id: id.clone(),
        mode: req.mode.unwrap_or(SessionMode::HumanVsHuman),
        human_seat: fivefold_core::Seat::PlayerOne,
        time_budget_ms: 500,
        seat1_eval: EngineEvalKind::Classical,
        seat2_eval: EngineEvalKind::Classical,
        state: gs,
        root_zobrist_hex: root_z,
        last_advice: None,
        cancel_flag: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        wdl_counted: false,
    };
    let wdl = state.session_wdl.read().unwrap().clone();
    let snap = build_snapshot(&mut sess, wdl);
    state.sessions.write().unwrap().insert(id, sess);
    let _ = RuleProfile::all_builtin();
    Ok(Json(snap))
}

pub async fn proof_to_dot(Json(req): Json<ProofDotRequest>) -> Json<ProofDotResponse> {
    Json(ProofDotResponse {
        dot: export_proof_dag_dot(&req.certificate),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiPvResponse {
    pub to_move: Color,
    pub lines: Vec<MultiPvLine>,
    pub refutations: Vec<DefenseRefutationEntry>,
    pub motifs: Vec<DetectedMotif>,
    pub book_match: Option<OpeningBookEntry>,
}

pub async fn get_opening_book() -> Json<Vec<OpeningBookEntry>> {
    Json(builtin_opening_book())
}

pub async fn get_multi_pv(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> ApiResult<MultiPvResponse> {
    let mut map = state.sessions.write().unwrap();
    let sess = map
        .get_mut(&id)
        .ok_or_else(|| err_resp(StatusCode::NOT_FOUND, "not_found", format!("unknown game '{id}'")))?;
    let to_move = sess.state.to_move_color.unwrap_or(Color::Black);
    let lines = search_multi_pv(
        &mut sess.state.board,
        &sess.state.profile,
        to_move,
        EvalMode::ClassicalOnly,
        SearchLimits {
            max_depth: 3,
            max_nodes: 8_000,
            time_limit_ms: 400,
            candidate_cap: 14,
        },
        4,
    );
    let refutations =
        analyze_defensive_refutations(&mut sess.state.board, &sess.state.profile, to_move, 6);
    let motifs = detect_board_motifs(&mut sess.state.board, &sess.state.profile, to_move);
    let book_match = lookup_opening_book(&sess.state.board).map(|(e, _)| e);

    Ok(Json(MultiPvResponse {
        to_move,
        lines,
        refutations,
        motifs,
        book_match,
    }))
}
