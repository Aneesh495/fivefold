use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};

use fivefold_core::{
    analyze_board_spatial, builtin_opening_atlas, builtin_renju_curriculum, export_annotated_sgf,
    format_gomocup_action_response, AnnotatedGameExport, Color, GameState, OpeningAtlasEntry,
    OpeningPhase, RenjuCurriculumCase, RuleProfile, RuleProfileId, Seat, SgfExportOptions,
    SpatialBoardReport, ZOBRIST,
};
use fivefold_eval::{evaluate_tactical_v2, TacticalEvalV2Breakdown};
use fivefold_search::{
    choose_engine_action, run_puct_guide, EngineConfig, EvalMode, PuctConfig, PuctSearchReport,
};
use fivefold_threat::{
    build_threat_space_graph, compute_threat_heatmap, inspect_opening_traps,
    verify_defensive_candidates_against_vcf, DefenseSuiteReport, OpeningTrapReport,
    ThreatHeatmapReport, ThreatSpaceGraph,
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
pub struct SpatialAndHeatmapResponse {
    pub session_id: String,
    pub to_move: Color,
    pub spatial: SpatialBoardReport,
    pub heatmap: ThreatHeatmapReport,
    pub eval_v2: TacticalEvalV2Breakdown,
    pub puct: PuctSearchReport,
    pub defense_suite: DefenseSuiteReport,
    pub gomocup_suggested_wire: String,
    pub threat_graph: ThreatSpaceGraph,
}

/// Returns the built-in official RIF Renju teaching & corner-case fixtures.
pub async fn get_renju_curriculum() -> Json<Vec<RenjuCurriculumCase>> {
    Json(builtin_renju_curriculum())
}

/// Returns searchable historical Swap2, Soosyrv-8, and Freestyle opening atlas entries.
pub async fn get_opening_atlas() -> Json<Vec<OpeningAtlasEntry>> {
    Json(builtin_opening_atlas())
}

#[derive(Debug, Clone, Deserialize)]
pub struct LoadCurriculumRequest {
    pub case_id: String,
}

/// Loads a specific Renju curriculum fixture into a fresh inspectable `GameSnapshot`.
pub async fn load_renju_curriculum_case(
    State(state): State<AppState>,
    Json(req): Json<LoadCurriculumRequest>,
) -> ApiResult<GameSnapshot> {
    let tc = builtin_renju_curriculum()
        .into_iter()
        .find(|c| c.id == req.case_id)
        .ok_or_else(|| err_resp(StatusCode::NOT_FOUND, "not_found", format!("unknown case '{}'", req.case_id)))?;
    let profile = RuleProfile::from_id(RuleProfileId::RenjuRifDirect);
    let mut gs = GameState::new(profile).map_err(|e| err_resp(StatusCode::BAD_REQUEST, "init", e.to_string()))?;
    for &(coord, color) in &tc.stones {
        gs.board
            .place_stone(coord, color)
            .map_err(|e| err_resp(StatusCode::BAD_REQUEST, "stone", e.to_string()))?;
    }
    gs.phase = OpeningPhase::NormalPlay;
    gs.to_move_color = Some(Color::Black);
    gs.active_seat = Seat::PlayerOne;

    let id = format!(
        "curr-{}",
        state
            .next_id
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    );
    let root_z = ZOBRIST.hash_state(&gs).to_hex();
    let mut sess = GameSession {
        id: id.clone(),
        mode: SessionMode::Practice,
        human_seat: Seat::PlayerOne,
        time_budget_ms: 400,
        seat1_eval: EngineEvalKind::Classical,
        seat2_eval: EngineEvalKind::Learned,
        state: gs,
        root_zobrist_hex: root_z,
        last_advice: None,
        cancel_flag: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        wdl_counted: false,
    };
    let wdl = state.session_wdl.read().unwrap().clone();
    let snap = build_snapshot(&mut sess, wdl);
    state.sessions.write().unwrap().insert(id, sess);
    Ok(Json(snap))
}

/// Computes full spatial metrics, threat heatmap, v2 tactical evaluation, PUCT visit guide,
/// defensive VCF survival check, and Gomocup wire output for session `id`.
pub async fn get_spatial_and_heatmap(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> ApiResult<SpatialAndHeatmapResponse> {
    let model = state.model.clone();
    let (mut state_copy, to_move) = {
        let map = state.sessions.read().unwrap();
        let sess = map.get(&id).ok_or_else(|| {
            err_resp(StatusCode::NOT_FOUND, "not_found", format!("unknown game '{id}'"))
        })?;
        (
            sess.state.clone(),
            sess.state.to_move_color.unwrap_or(Color::Black),
        )
    };

    let session_id = id.clone();
    let res = tokio::task::spawn_blocking(move || {
        let spatial = analyze_board_spatial(&state_copy.board, 16);
        let heatmap = compute_threat_heatmap(&mut state_copy.board, &state_copy.profile, 16);
        let eval_v2 = evaluate_tactical_v2(&mut state_copy.board, &state_copy.profile, to_move);
        let puct = run_puct_guide(
            &mut state_copy.board,
            &state_copy.profile,
            to_move,
            Some(&model),
            PuctConfig {
                simulations: 48,
                c_puct: 1.45,
                max_depth: 5,
                max_children_per_node: 12,
            },
        );
        let defense_suite = verify_defensive_candidates_against_vcf(
            &mut state_copy.board,
            &state_copy.profile,
            to_move,
            7,
            8,
        );
        let threat_graph =
            build_threat_space_graph(&mut state_copy.board, &state_copy.profile, to_move);
        let gomocup_suggested_wire = choose_engine_action(
            &mut state_copy,
            EvalMode::ClassicalOnly,
            EngineConfig::default(),
        )
        .map(|adv| format_gomocup_action_response(&adv.recommended_action, None))
        .unwrap_or_else(|| "PASS".to_string());

        SpatialAndHeatmapResponse {
            session_id,
            to_move,
            spatial,
            heatmap,
            eval_v2,
            puct,
            defense_suite,
            gomocup_suggested_wire,
            threat_graph,
        }
    })
    .await
    .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, "heatmap_error", e.to_string()))?;

    Ok(Json(res))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SgfAndTrapsResponse {
    pub session_id: String,
    pub export: AnnotatedGameExport,
    pub swap_traps: OpeningTrapReport,
}

/// Exports full tournament SGF annotations, Markdown move sheet, and Swap2/Soosyrv trap analysis.
pub async fn get_sgf_and_traps(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> ApiResult<SgfAndTrapsResponse> {
    let gs = {
        let map = state.sessions.read().unwrap();
        let sess = map.get(&id).ok_or_else(|| {
            err_resp(StatusCode::NOT_FOUND, "not_found", format!("unknown game '{id}'"))
        })?;
        sess.state.clone()
    };

    let res = tokio::task::spawn_blocking(move || {
        let export = export_annotated_sgf(
            &gs,
            &SgfExportOptions {
                include_final_ascii: true,
                ..Default::default()
            },
        );
        let swap_traps = inspect_opening_traps(&gs);
        SgfAndTrapsResponse {
            session_id: id,
            export,
            swap_traps,
        }
    })
    .await
    .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, "sgf_export_err", e.to_string()))?;

    Ok(Json(res))
}
