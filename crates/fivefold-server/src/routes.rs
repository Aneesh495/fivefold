use std::path::PathBuf;
use std::sync::atomic::Ordering;

use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};

use fivefold_core::{
    explain_cell, parse_psq_with_profile, parse_sgf_with_profile, validate_and_replay_record,
    Action, Color, CoreError, FivefoldRecord, GameState, RuleProfile, Seat, ZOBRIST,
};
use fivefold_search::{choose_engine_action, EngineConfig, EvalMode, SearchLimits};
use fivefold_threat::{
    analyze_threats, solve_dfpn, solve_vcf, solve_vct, DfpnLimits, VcfLimits, VctLimits,
};
use fivefold_verify::verify_proof_certificate;

use crate::analytics::{
    compare_live_board, create_from_fen, evaluate_live_swap, export_fen, get_counterexamples,
    get_multi_pv, get_opening_book, get_rif26_openings, proof_to_dot,
};
use crate::heatmap_api::{
    get_opening_atlas, get_renju_curriculum, get_sgf_and_traps, get_spatial_and_heatmap,
    load_renju_curriculum_case,
};
use crate::live_match_runner::{
    get_game_variations, get_model_calibration, run_game_audit_log, run_quick_match_arena,
    run_swiss_match_handler,
};
use crate::session_store::get_server_metrics;
use crate::dto::{
    AnalyzeRequest, ApplyActionRequest, BoardAnalysisResponse, BotMoveRequest, CreateGameRequest,
    EngineEvalKind, ErrorResponse, ExplainSquareRequest, GameSnapshot, HealthResponse,
    ImportRecordRequest, PracticePuzzle, ReplayResponse, ReplayStepView, SessionMode,
};
use crate::puzzles::{builtin_practice_puzzles, builtin_sample_records};
use crate::sessions::{build_snapshot, AppState};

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

pub fn build_router(state: AppState, web_dist_dir: Option<PathBuf>) -> Router {
    let api = Router::new()
        .route("/api/health", get(health))
        .route("/api/metrics/server", get(get_server_metrics))
        .route("/api/profiles", get(list_profiles))
        .route("/api/puzzles", get(list_puzzles))
        .route("/api/samples", get(list_samples))
        .route("/api/counterexamples", get(get_counterexamples))
        .route("/api/openings/rif26", get(get_rif26_openings))
        .route("/api/openings/book", get(get_opening_book))
        .route("/api/openings/atlas", get(get_opening_atlas))
        .route("/api/renju/curriculum", get(get_renju_curriculum))
        .route("/api/renju/curriculum/load", post(load_renju_curriculum_case))
        .route("/api/arena/quick-match", post(run_quick_match_arena))
        .route("/api/arena/swiss", post(run_swiss_match_handler))
        .route("/api/calibration", get(get_model_calibration))
        .route("/api/proof-dot", post(proof_to_dot))
        .route("/api/games", post(create_game))
        .route("/api/games/from-fen", post(create_from_fen))
        .route("/api/games/{id}", get(get_game))
        .route("/api/games/{id}/action", post(apply_game_action))
        .route("/api/games/{id}/bot-move", post(run_bot_move))
        .route("/api/games/{id}/undo", post(undo_game_move))
        .route("/api/games/{id}/analyze", post(analyze_game))
        .route("/api/games/{id}/multi-pv", get(get_multi_pv))
        .route("/api/games/{id}/spatial-heatmap", get(get_spatial_and_heatmap))
        .route("/api/games/{id}/sgf-export", get(get_sgf_and_traps))
        .route("/api/games/{id}/variations", get(get_game_variations))
        .route("/api/games/{id}/audit-log", post(run_game_audit_log))
        .route("/api/games/{id}/explain", post(explain_square))
        .route("/api/games/{id}/compare-profiles", get(compare_live_board))
        .route("/api/games/{id}/swap-eval", get(evaluate_live_swap))
        .route("/api/games/{id}/fen", get(export_fen))
        .route("/api/games/{id}/cancel", post(cancel_game_action))
        .route("/api/games/{id}/export", get(export_game_record))
        .route("/api/records/import", post(import_and_replay_record))
        .with_state(state)
        .layer(CorsLayer::permissive());

    if let Some(dist) = web_dist_dir {
        if dist.exists() {
            let index = dist.join("index.html");
            let static_service = ServeDir::new(dist).not_found_service(ServeFile::new(index));
            return api.fallback_service(static_service);
        }
    }
    api.fallback(fallback_no_dist)
}

async fn fallback_no_dist() -> Response {
    (
        StatusCode::OK,
        "Fivefold API server running. Build web/ (`npm run build`) to serve the interactive UI.",
    )
        .into_response()
}

async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        model_id: state.model.model_id.clone(),
        model_sha256: state.model.weights_sha256.clone(),
        profiles_count: RuleProfile::all_builtin().len(),
        puzzles_count: builtin_practice_puzzles().len(),
    })
}

async fn list_profiles() -> Json<Vec<RuleProfile>> {
    Json(RuleProfile::all_builtin())
}

async fn list_puzzles() -> Json<Vec<PracticePuzzle>> {
    Json(builtin_practice_puzzles())
}

async fn list_samples() -> Json<Vec<FivefoldRecord>> {
    Json(builtin_sample_records())
}

async fn create_game(
    State(state): State<AppState>,
    Json(req): Json<CreateGameRequest>,
) -> ApiResult<GameSnapshot> {
    let profile = RuleProfile::from_slug(&req.profile_slug)
        .map_err(|e| err_resp(StatusCode::BAD_REQUEST, "unknown_profile", e.to_string()))?;
    let snap = state
        .create_session(
            profile,
            req.mode,
            req.human_seat,
            req.time_budget_ms,
            req.seat1_eval,
            req.seat2_eval,
            req.puzzle_id,
        )
        .map_err(|e| err_resp(StatusCode::BAD_REQUEST, "create_failed", e))?;
    Ok(Json(snap))
}

async fn get_game(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> ApiResult<GameSnapshot> {
    let wdl = state.session_wdl.read().unwrap().clone();
    let mut map = state.sessions.write().unwrap();
    let sess = map
        .get_mut(&id)
        .ok_or_else(|| err_resp(StatusCode::NOT_FOUND, "not_found", format!("unknown game '{id}'")))?;
    Ok(Json(build_snapshot(sess, wdl)))
}

async fn apply_game_action(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<ApplyActionRequest>,
) -> ApiResult<GameSnapshot> {
    let mut map = state.sessions.write().unwrap();
    let sess = map
        .get_mut(&id)
        .ok_or_else(|| err_resp(StatusCode::NOT_FOUND, "not_found", format!("unknown game '{id}'")))?;
    sess.cancel_flag.store(false, Ordering::Relaxed);

    if let Err(err) = sess.state.apply_action(req.action.clone()) {
        let expl = match &req.action {
            Action::PlaceStone { coord } => Some(explain_cell(&mut sess.state, *coord)),
            _ => None,
        };
        let code = match err {
            CoreError::ForbiddenMove { .. } => "forbidden_move",
            CoreError::WrongPhase { .. } => "wrong_phase",
            CoreError::TerminalContinuation => "terminal_continuation",
            CoreError::OccupiedSquare { .. } => "occupied_square",
            CoreError::OutOfBounds { .. } => "out_of_bounds",
            CoreError::OpeningConstraint { .. } => "opening_constraint",
            _ => "illegal_action",
        };
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: err.to_string(),
                code: code.to_string(),
                explanation: expl,
            }),
        ));
    }
    sess.last_advice = None;
    state.record_outcome_if_finished(sess);
    let wdl = state.session_wdl.read().unwrap().clone();
    Ok(Json(build_snapshot(sess, wdl)))
}

async fn run_bot_move(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<BotMoveRequest>,
) -> ApiResult<GameSnapshot> {
    // Snapshot state for bounded off-lock search? Fast enough in-memory per session; clone GameState!
    let (mut game_copy, budget_ms, eval_kind, cancel_flag) = {
        let mut map = state.sessions.write().unwrap();
        let sess = map.get_mut(&id).ok_or_else(|| {
            err_resp(StatusCode::NOT_FOUND, "not_found", format!("unknown game '{id}'"))
        })?;
        if sess.state.phase.is_terminal() {
            return Err(err_resp(
                StatusCode::BAD_REQUEST,
                "terminal_continuation",
                "game is already finished".to_string(),
            ));
        }
        sess.cancel_flag.store(false, Ordering::Relaxed);
        let eval_kind = req.eval_kind.unwrap_or_else(|| {
            if sess.state.active_seat == Seat::PlayerOne {
                sess.seat1_eval
            } else {
                sess.seat2_eval
            }
        });
        let budget = req.time_budget_ms.unwrap_or(sess.time_budget_ms).clamp(50, 10_000);
        (
            sess.state.clone(),
            budget,
            eval_kind,
            sess.cancel_flag.clone(),
        )
    };

    let model = state.model.clone();
    let advice = tokio::task::spawn_blocking(move || {
        let mode = match eval_kind {
            EngineEvalKind::Classical => EvalMode::ClassicalOnly,
            EngineEvalKind::Learned => EvalMode::LearnedBlended {
                net: &model,
                value_weight: 0.25,
            },
        };
        choose_engine_action(
            &mut game_copy,
            mode,
            EngineConfig {
                search_limits: SearchLimits {
                    max_depth: 4,
                    max_nodes: 35_000,
                    time_limit_ms: budget_ms,
                    candidate_cap: 16,
                },
                vcf_limits: VcfLimits {
                    max_depth: 10,
                    max_nodes: 15_000,
                    time_limit_ms: (budget_ms / 4).max(40),
                },
                vct_limits: None,
                seed: 2026,
            },
        )
    })
    .await
    .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, "engine_panic", e.to_string()))?;

    if cancel_flag.load(Ordering::Relaxed) {
        return Err(err_resp(
            StatusCode::CONFLICT,
            "cancelled",
            "bot search was cancelled by user".to_string(),
        ));
    }

    let adv = advice.ok_or_else(|| {
        err_resp(
            StatusCode::BAD_REQUEST,
            "no_legal_moves",
            "no legal actions available".to_string(),
        )
    })?;

    let mut map = state.sessions.write().unwrap();
    let sess = map
        .get_mut(&id)
        .ok_or_else(|| err_resp(StatusCode::NOT_FOUND, "not_found", format!("unknown game '{id}'")))?;
    if sess.cancel_flag.load(Ordering::Relaxed) {
        return Err(err_resp(
            StatusCode::CONFLICT,
            "cancelled",
            "bot move cancelled before commit".to_string(),
        ));
    }
    sess.state
        .apply_action(adv.recommended_action.clone())
        .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, "bot_illegal", e.to_string()))?;
    sess.last_advice = Some(adv);
    state.record_outcome_if_finished(sess);
    let wdl = state.session_wdl.read().unwrap().clone();
    Ok(Json(build_snapshot(sess, wdl)))
}

async fn undo_game_move(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> ApiResult<GameSnapshot> {
    let mut map = state.sessions.write().unwrap();
    let sess = map
        .get_mut(&id)
        .ok_or_else(|| err_resp(StatusCode::NOT_FOUND, "not_found", format!("unknown game '{id}'")))?;
    sess.state
        .undo()
        .map_err(|e| err_resp(StatusCode::BAD_REQUEST, "empty_history", e.to_string()))?;
    // If human vs bot and we landed on bot's turn while human has earlier moves, allow single-step
    // undo so Swap2 / Soosyrv choice steps can be inspected one by one cleanly.
    let _ = SessionMode::HumanVsBot;
    sess.last_advice = None;
    let wdl = state.session_wdl.read().unwrap().clone();
    Ok(Json(build_snapshot(sess, wdl)))
}

async fn explain_square(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<ExplainSquareRequest>,
) -> ApiResult<fivefold_core::CellExplanation> {
    let mut map = state.sessions.write().unwrap();
    let sess = map
        .get_mut(&id)
        .ok_or_else(|| err_resp(StatusCode::NOT_FOUND, "not_found", format!("unknown game '{id}'")))?;
    Ok(Json(explain_cell(&mut sess.state, req.coord)))
}

async fn analyze_game(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<AnalyzeRequest>,
) -> ApiResult<BoardAnalysisResponse> {
    let (mut game_copy, budget_ms) = {
        let map = state.sessions.read().unwrap();
        let sess = map.get(&id).ok_or_else(|| {
            err_resp(StatusCode::NOT_FOUND, "not_found", format!("unknown game '{id}'"))
        })?;
        (
            sess.state.clone(),
            req.time_budget_ms.unwrap_or(sess.time_budget_ms).clamp(100, 5_000),
        )
    };

    let attacker = req
        .attacker
        .or(game_copy.to_move_color)
        .unwrap_or(Color::Black);
    let run_vcf = req.run_vcf.unwrap_or(true);
    let run_vct = req.run_vct.unwrap_or(true);
    let run_dfpn = req
        .run_dfpn
        .unwrap_or(game_copy.profile.board_size <= 7);

    let res = tokio::task::spawn_blocking(move || {
        let state_zobrist_hex = ZOBRIST.hash_state(&game_copy).to_hex();
        let threat_analysis =
            analyze_threats(&mut game_copy.board, &game_copy.profile, attacker);
        let opening_tag = match game_copy.profile.opening_protocol {
            fivefold_core::OpeningProtocol::Free => "free",
            fivefold_core::OpeningProtocol::Swap2 => "swap2",
            fivefold_core::OpeningProtocol::Soosyrv8 => "soosyrv8",
        };

        let (vcf_certificate, vcf_verification) = if run_vcf {
            let cert = solve_vcf(
                "live-vcf",
                &mut game_copy.board,
                &game_copy.profile,
                opening_tag,
                attacker,
                VcfLimits {
                    max_depth: 12,
                    max_nodes: 30_000,
                    time_limit_ms: (budget_ms / 2).max(100),
                },
            );
            let vr = verify_proof_certificate(&cert);
            (Some(cert), Some(vr))
        } else {
            (None, None)
        };

        let (vct_certificate, vct_verification) = if run_vct {
            let cert = solve_vct(
                "live-vct",
                &mut game_copy.board,
                &game_copy.profile,
                opening_tag,
                attacker,
                VctLimits {
                    max_depth: 6,
                    max_nodes: 20_000,
                    time_limit_ms: (budget_ms / 2).max(100),
                    vcf_leaf_depth: 8,
                },
            );
            let vr = verify_proof_certificate(&cert);
            (Some(cert), Some(vr))
        } else {
            (None, None)
        };

        let (dfpn_certificate, dfpn_verification) = if run_dfpn && game_copy.profile.board_size <= 9 {
            let cert = solve_dfpn(
                "live-dfpn",
                &mut game_copy.board,
                &game_copy.profile,
                opening_tag,
                attacker,
                DfpnLimits {
                    max_nodes: 30_000,
                    time_limit_ms: budget_ms,
                    max_ply: 12,
                    exhaustive_legal_moves: game_copy.profile.board_size <= 7,
                },
            );
            let vr = verify_proof_certificate(&cert);
            (Some(cert), Some(vr))
        } else {
            (None, None)
        };

        let advice = choose_engine_action(
            &mut game_copy,
            EvalMode::ClassicalOnly,
            EngineConfig {
                search_limits: SearchLimits {
                    max_depth: 3,
                    max_nodes: 12_000,
                    time_limit_ms: (budget_ms / 2).max(100),
                    candidate_cap: 14,
                },
                vcf_limits: VcfLimits {
                    max_depth: 8,
                    max_nodes: 8_000,
                    time_limit_ms: 80,
                },
                vct_limits: None,
                seed: 99,
            },
        );

        BoardAnalysisResponse {
            state_zobrist_hex,
            attacker,
            threat_analysis,
            vcf_certificate,
            vcf_verification,
            vct_certificate,
            vct_verification,
            dfpn_certificate,
            dfpn_verification,
            advice,
        }
    })
    .await
    .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, "analysis_failed", e.to_string()))?;

    Ok(Json(res))
}

async fn cancel_game_action(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> ApiResult<GameSnapshot> {
    let wdl = state.session_wdl.read().unwrap().clone();
    let mut map = state.sessions.write().unwrap();
    let sess = map
        .get_mut(&id)
        .ok_or_else(|| err_resp(StatusCode::NOT_FOUND, "not_found", format!("unknown game '{id}'")))?;
    sess.cancel_flag.store(true, Ordering::Relaxed);
    Ok(Json(build_snapshot(sess, wdl)))
}

async fn export_game_record(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> ApiResult<FivefoldRecord> {
    let map = state.sessions.read().unwrap();
    let sess = map
        .get(&id)
        .ok_or_else(|| err_resp(StatusCode::NOT_FOUND, "not_found", format!("unknown game '{id}'")))?;
    Ok(Json(FivefoldRecord::from_game_state(
        &sess.id,
        &sess.state,
        "Exported from Fivefold interactive session",
    )))
}

async fn import_and_replay_record(
    Json(req): Json<ImportRecordRequest>,
) -> ApiResult<ReplayResponse> {
    let record: FivefoldRecord = match req.format.trim().to_ascii_lowercase().as_str() {
        "json" => serde_json::from_str(&req.content)
            .map_err(|e| err_resp(StatusCode::BAD_REQUEST, "record_parse", e.to_string()))?,
        "sgf" => parse_sgf_with_profile("imported-sgf", &req.content, req.profile_slug.as_deref())
            .map_err(|e| err_resp(StatusCode::BAD_REQUEST, "sgf_parse", e.to_string()))?,
        "psq" => parse_psq_with_profile("imported-psq", &req.content, req.profile_slug.as_deref())
            .map_err(|e| err_resp(StatusCode::BAD_REQUEST, "psq_parse", e.to_string()))?,
        other => {
            return Err(err_resp(
                StatusCode::BAD_REQUEST,
                "unsupported_format",
                format!("unsupported format '{other}'"),
            ))
        }
    };

    let (_, validated) = validate_and_replay_record(&record)
        .map_err(|e| err_resp(StatusCode::BAD_REQUEST, "validation_failed", e.to_string()))?;

    let profile = RuleProfile::from_slug(&record.profile_slug)
        .map_err(|e| err_resp(StatusCode::BAD_REQUEST, "unknown_profile", e.to_string()))?;
    let mut st = GameState::new(profile)
        .map_err(|e| err_resp(StatusCode::BAD_REQUEST, "init_failed", e.to_string()))?;
    for init in &record.initial_stones {
        let _ = st.board.place_stone(init.coord, init.color);
    }

    let n = st.profile.board_size;
    let mut steps = Vec::with_capacity(record.actions.len() + 1);
    steps.push(ReplayStepView {
        ply: 0,
        label: "Root".to_string(),
        phase_label: st.phase.label().to_string(),
        black_seat: st.black_seat,
        white_seat: st.white_seat,
        active_seat: st.active_seat,
        to_move_color: st.to_move_color,
        zobrist_hex: ZOBRIST.hash_state(&st).to_hex(),
        cells: st.board.cells().iter().map(|c| c.color()).collect(),
        last_move: None,
    });

    for (idx, act) in record.actions.iter().enumerate() {
        st.apply_action_with_foul_loss(act.clone(), record.allow_foul_loss)
            .map_err(|e| err_resp(StatusCode::BAD_REQUEST, "replay_error", e.to_string()))?;
        let last_move = match act {
            Action::PlaceStone { coord } | Action::SelectFifthMove { coord } => Some(*coord),
            _ => None,
        };
        let label = match act {
            Action::PlaceStone { coord } => format!("Move {}: {}", idx + 1, coord.to_algebraic(n)),
            Action::SwapChoice { decision } => format!("Swap: {decision:?}"),
            Action::ProposeFifthMoves { candidates } => {
                format!("Propose {} 5th moves", candidates.len())
            }
            Action::SelectFifthMove { coord } => format!("Select 5th: {}", coord.to_algebraic(n)),
            Action::Resign { seat } => format!("{} resigned", seat.label()),
        };
        steps.push(ReplayStepView {
            ply: idx + 1,
            label,
            phase_label: st.phase.label().to_string(),
            black_seat: st.black_seat,
            white_seat: st.white_seat,
            active_seat: st.active_seat,
            to_move_color: st.to_move_color,
            zobrist_hex: ZOBRIST.hash_state(&st).to_hex(),
            cells: st.board.cells().iter().map(|c| c.color()).collect(),
            last_move,
        });
    }

    Ok(Json(ReplayResponse {
        record,
        root_zobrist_hex: validated.root_zobrist_hex,
        final_zobrist_hex: validated.final_zobrist_hex,
        steps,
    }))
}
