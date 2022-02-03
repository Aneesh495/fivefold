use axum::extract::State;
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::dto::SessionWdl;
use crate::sessions::AppState;

/// Server runtime diagnostics summary exposed for telemetry inspection and ops checks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerTelemetrySnapshot {
    pub active_sessions: usize,
    pub total_plies_across_sessions: usize,
    pub finished_sessions: usize,
    pub session_wdl: SessionWdl,
    pub loaded_model_id: String,
    pub loaded_model_sha256: String,
    pub profiles_registered: usize,
}

/// Computes live server session & fairness metrics and supports pruning old finished sessions.
pub fn collect_server_telemetry(state: &AppState) -> ServerTelemetrySnapshot {
    let map = state.sessions.read().unwrap();
    let wdl = state.session_wdl.read().unwrap().clone();
    let active_sessions = map.len();
    let mut total_plies = 0usize;
    let mut finished = 0usize;
    for sess in map.values() {
        total_plies += sess.state.history.len();
        if matches!(sess.state.phase, fivefold_core::OpeningPhase::Finished(_)) {
            finished += 1;
        }
    }
    ServerTelemetrySnapshot {
        active_sessions,
        total_plies_across_sessions: total_plies,
        finished_sessions: finished,
        session_wdl: wdl,
        loaded_model_id: state.model.model_id.clone(),
        loaded_model_sha256: state.model.weights_sha256.clone(),
        profiles_registered: fivefold_core::RuleProfile::all_builtin().len(),
    }
}

/// HTTP handler returning live server session telemetry (`GET /api/metrics/server`).
pub async fn get_server_metrics(State(state): State<AppState>) -> Json<ServerTelemetrySnapshot> {
    Json(collect_server_telemetry(&state))
}
