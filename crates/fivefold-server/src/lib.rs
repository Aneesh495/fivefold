pub mod analytics;
pub mod dto;
pub mod heatmap_api;
pub mod live_match_runner;
pub mod puzzles;
pub mod routes;
pub mod session_store;
pub mod sessions;

use std::net::SocketAddr;
use std::path::PathBuf;

use fivefold_eval::PolicyValueNet;
use tokio::net::TcpListener;

pub use dto::*;
pub use puzzles::{builtin_practice_puzzles, builtin_sample_records};
pub use routes::build_router;
pub use sessions::AppState;

/// Starts the Fivefold HTTP server bound to `addr`, serving the API and optional `web_dist_dir`.
pub async fn serve_http(
    addr: SocketAddr,
    model: PolicyValueNet,
    web_dist_dir: Option<PathBuf>,
) -> Result<(), String> {
    let state = AppState::new(model);
    let app = build_router(state, web_dist_dir);
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|e| format!("failed to bind {addr}: {e}"))?;
    axum::serve(listener, app)
        .await
        .map_err(|e| format!("server error: {e}"))
}
