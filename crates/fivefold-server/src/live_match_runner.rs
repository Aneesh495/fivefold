use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};

use fivefold_arena::{
    build_arena_rollup_report, run_arena_campaign, run_swiss_tournament, ArenaConfig,
    ArenaRollupReport, SwissCompetitor, SwissTournamentReport,
};
use fivefold_core::{
    build_threat_matrix, encode_compact_fen, render_ascii_board, Color, Coord, DiffTape,
    RuleProfileId, ThreatMatrix, VariationTree,
};
use fivefold_eval::{
    evaluate_value_calibration, generate_self_play_dataset, run_eval_ablation, EvalAblationReport,
    ValueCalibrationReport,
};
use fivefold_threat::{
    audit_proof_certificate_structure, solve_threat_tree, DependencyStepTrace, ProofAuditReport,
    ThreatTreeLimits,
};
use fivefold_verify::ArenaSummary;

use crate::dto::ErrorResponse;
use crate::sessions::AppState;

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

#[derive(Debug, Clone, Deserialize)]
pub struct QuickMatchRequest {
    pub games: Option<usize>,
    pub max_plies: Option<usize>,
    pub seed: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuickMatchResponse {
    pub elapsed_ms: u64,
    pub summary: ArenaSummary,
    pub rollup: ArenaRollupReport,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationResponse {
    pub model_id: String,
    pub weights_sha256: String,
    pub calibration: ValueCalibrationReport,
    pub ablation: EvalAblationReport,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameVariationResponse {
    pub session_id: String,
    pub ply_count: usize,
    pub tape_integrity_ok: bool,
    pub compact_fen: String,
    pub sgf: String,
    pub ascii_board: String,
    pub threat_matrix: ThreatMatrix,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuditLogRequest {
    pub attacker: Option<Color>,
    pub max_depth: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameAuditLogResponse {
    pub session_id: String,
    pub report: ProofAuditReport,
    pub trace_steps: Vec<DependencyStepTrace>,
    pub dependency_roots_evaluated: usize,
}

/// Runs a bounded side-swapped Engine-vs-Engine quick-match arena (default 12 games) using the
/// server's loaded model vs classical baseline.
pub async fn run_quick_match_arena(
    State(state): State<AppState>,
    Json(req): Json<QuickMatchRequest>,
) -> ApiResult<QuickMatchResponse> {
    let start = std::time::Instant::now();
    let games = req.games.unwrap_or(12).clamp(4, 120);
    let max_plies = req.max_plies.unwrap_or(28).clamp(8, 80);
    let seed = req.seed.unwrap_or(0x5f1f_2026);
    let model = state.model.clone();

    let summary = tokio::task::spawn_blocking(move || {
        run_arena_campaign(
            &model,
            ArenaConfig {
                total_games: games,
                seed,
                search_depth: 2,
                max_nodes_per_move: 220,
                time_limit_ms_per_move: 25,
                max_plies_per_game: max_plies,
            },
        )
    })
    .await
    .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, "arena_join_error", e.to_string()))?;

    let rollup = build_arena_rollup_report(&summary);
    Ok(Json(QuickMatchResponse {
        elapsed_ms: start.elapsed().as_millis() as u64,
        summary,
        rollup,
    }))
}

/// Returns calibration reliability bins and classical-vs-learned ablation for the loaded model.
pub async fn get_model_calibration(State(state): State<AppState>) -> ApiResult<CalibrationResponse> {
    let model = state.model.clone();
    let res = tokio::task::spawn_blocking(move || {
        let (_train, holdout, _sha) = generate_self_play_dataset(6, 0xCA11_B4A7);
        let calibration = evaluate_value_calibration(&model, &holdout, 6);
        let ablation = run_eval_ablation(&holdout, &[(*model).clone()]);
        CalibrationResponse {
            model_id: model.model_id.clone(),
            weights_sha256: model.weights_sha256.clone(),
            calibration,
            ablation,
        }
    })
    .await
    .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, "calib_error", e.to_string()))?;

    Ok(Json(res))
}

/// Returns a variation tree, SGF export, diff tape integrity status, ASCII view, and full
/// bidirectional `ThreatMatrix` for the specified live session.
pub async fn get_game_variations(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> ApiResult<GameVariationResponse> {
    let mut map = state.sessions.write().unwrap();
    let sess = map
        .get_mut(&id)
        .ok_or_else(|| err_resp(StatusCode::NOT_FOUND, "not_found", format!("unknown game '{id}'")))?;

    let mut stone_moves: Vec<(Coord, Color)> = Vec::new();
    let mut tree = VariationTree::new(&sess.state.profile);
    let mut parent = 0usize;
    for item in &sess.state.history {
        if let fivefold_core::Action::PlaceStone { coord } = item.action {
            if let Some(color) = item.placed_color {
                stone_moves.push((coord, color));
                if let Ok(nid) = tree.add_child(parent, coord, color, String::new(), None) {
                    parent = nid;
                }
            }
        }
    }

    let tape_ok = DiffTape::from_moves(&sess.state.profile, &stone_moves, 4)
        .and_then(|t| t.verify_integrity())
        .is_ok();
    let compact_fen = encode_compact_fen(&sess.state);
    let sgf = tree.to_sgf();
    let last_coord = stone_moves.last().map(|&(c, _)| c);
    let ascii_board = render_ascii_board(&sess.state.board, last_coord);
    let threat_matrix = build_threat_matrix(&mut sess.state.board, &sess.state.profile, 12);

    Ok(Json(GameVariationResponse {
        session_id: id,
        ply_count: sess.state.history.len(),
        tape_integrity_ok: tape_ok,
        compact_fen,
        sgf,
        ascii_board,
        threat_matrix,
    }))
}

/// Runs dependency threat-tree proof search and returns its structured `ProofAuditReport`.
pub async fn run_game_audit_log(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(req): Json<AuditLogRequest>,
) -> ApiResult<GameAuditLogResponse> {
    let (board, profile, to_move, phase_str) = {
        let map = state.sessions.read().unwrap();
        let sess = map.get(&id).ok_or_else(|| {
            err_resp(StatusCode::NOT_FOUND, "not_found", format!("unknown game '{id}'"))
        })?;
        let attacker = req
            .attacker
            .or(sess.state.to_move_color)
            .unwrap_or(Color::Black);
        (
            sess.state.board.clone(),
            sess.state.profile.clone(),
            attacker,
            format!("{:?}", sess.state.phase),
        )
    };

    let depth = req.max_depth.unwrap_or(9).clamp(3, 13);
    let session_id = id.clone();
    let res = tokio::task::spawn_blocking(move || {
        let out = solve_threat_tree(
            &format!("session-{session_id}-audit"),
            &board,
            &profile,
            &phase_str,
            to_move,
            ThreatTreeLimits {
                max_depth: depth,
                max_nodes: 12_000,
                include_open_threes: true,
                max_defenses_per_threat: 8,
            },
        );
        let report = audit_proof_certificate_structure(&out.certificate);
        GameAuditLogResponse {
            session_id,
            report,
            trace_steps: out.trace_steps,
            dependency_roots_evaluated: out.dependency_roots_evaluated,
        }
    })
    .await
    .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, "audit_error", e.to_string()))?;

    Ok(Json(res))
}

#[derive(Debug, Clone, Deserialize)]
pub struct SwissMatchRequest {
    pub profile_slug: Option<String>,
    pub rounds: Option<usize>,
}

/// Runs a multi-engine Swiss tournament with Buchholz & Sonneborn-Berger tiebreakers.
pub async fn run_swiss_match_handler(
    State(state): State<AppState>,
    Json(req): Json<SwissMatchRequest>,
) -> ApiResult<SwissTournamentReport> {
    let profile_id = req
        .profile_slug
        .as_deref()
        .and_then(|s| fivefold_core::RuleProfile::from_slug(s).ok().map(|p| p.id))
        .unwrap_or(RuleProfileId::Freestyle15);
    let rounds = req.rounds.unwrap_or(3).clamp(1, 6);
    let model = state.model.clone();

    let res = tokio::task::spawn_blocking(move || {
        let competitors = vec![
            SwissCompetitor {
                competitor_id: "classical-d2".to_string(),
                display_name: "Classical Alpha-Beta".to_string(),
                use_learned: false,
                use_puct: false,
                depth: 2,
                max_nodes: 240,
            },
            SwissCompetitor {
                competitor_id: "learned-d2".to_string(),
                display_name: "Learned Policy+Value".to_string(),
                use_learned: true,
                use_puct: false,
                depth: 2,
                max_nodes: 240,
            },
            SwissCompetitor {
                competitor_id: "puct-guide".to_string(),
                display_name: "PUCT MCTS Guide".to_string(),
                use_learned: true,
                use_puct: true,
                depth: 2,
                max_nodes: 200,
            },
            SwissCompetitor {
                competitor_id: "classical-d1".to_string(),
                display_name: "Fast Classical D1".to_string(),
                use_learned: false,
                use_puct: false,
                depth: 1,
                max_nodes: 120,
            },
        ];
        run_swiss_tournament(profile_id, &competitors, &model, rounds, 24)
    })
    .await
    .map_err(|e| err_resp(StatusCode::INTERNAL_SERVER_ERROR, "swiss_error", e.to_string()))?;

    Ok(Json(res))
}
