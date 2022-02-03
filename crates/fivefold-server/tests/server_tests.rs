use axum::body::Body;
use axum::http::{Request, StatusCode};
use fivefold_core::{Action, Coord, SwapDecision};
use fivefold_eval::PolicyValueNet;
use fivefold_server::{build_router, AppState, GameSnapshot};
use serde_json::Value;
use tower::util::ServiceExt;

async fn json_req(
    app: &axum::Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let builder = Request::builder().method(method).uri(uri);
    let req = if let Some(b) = body {
        builder
            .header("content-type", "application/json")
            .body(Body::from(b.to_string()))
            .unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 4 * 1024 * 1024)
        .await
        .unwrap();
    let val: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, val)
}

#[tokio::test]
async fn server_supports_swap2_renju_explanations_analysis_and_replay() {
    let model = PolicyValueNet::init_seeded("test-srv", 101, 0.01);
    let app = build_router(AppState::new(model), None);

    let (st, health) = json_req(&app, "GET", "/api/health", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(health["status"], "ok");

    let (st, profs) = json_req(&app, "GET", "/api/profiles", None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(profs.as_array().unwrap().len() >= 8);

    // 1. Create a Swap2 game and play 3 stones + TakeWhite + bot move + undo!
    let (st, g) = json_req(
        &app,
        "POST",
        "/api/games",
        Some(serde_json::json!({
            "profile_slug": "standard-swap2",
            "mode": "human_vs_bot",
            "human_seat": "player_one",
            "time_budget_ms": 200
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let snap: GameSnapshot = serde_json::from_value(g).unwrap();
    let gid = snap.session_id.clone();

    for c in [Coord::new(7, 7), Coord::new(7, 8), Coord::new(8, 8)] {
        let act = Action::PlaceStone { coord: c };
        let (s, _) = json_req(
            &app,
            "POST",
            &format!("/api/games/{gid}/action"),
            Some(serde_json::json!({ "action": act })),
        )
        .await;
        assert_eq!(s, StatusCode::OK);
    }

    let (s, _) = json_req(
        &app,
        "POST",
        &format!("/api/games/{gid}/action"),
        Some(serde_json::json!({
            "action": Action::SwapChoice { decision: SwapDecision::TakeWhite }
        })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    let (s, bot_snap) = json_req(
        &app,
        "POST",
        &format!("/api/games/{gid}/bot-move"),
        Some(serde_json::json!({ "time_budget_ms": 150 })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(bot_snap["stone_count"], 4);

    let (s, undo_snap) = json_req(&app, "POST", &format!("/api/games/{gid}/undo"), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(undo_snap["stone_count"], 3);

    // 2. Create Renju puzzle session and verify illegal 3x3 explanation!
    let (s, pz) = json_req(
        &app,
        "POST",
        "/api/games",
        Some(serde_json::json!({
            "profile_slug": "renju-rif",
            "mode": "practice",
            "puzzle_id": "renju-apparent-3x3-resolution"
        })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let pid = pz["session_id"].as_str().unwrap().to_string();

    // Legal apparent 3x3 at (7,7)
    let (s, expl_legal) = json_req(
        &app,
        "POST",
        &format!("/api/games/{pid}/explain"),
        Some(serde_json::json!({ "coord": { "row": 7, "col": 7 } })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(expl_legal["is_legal"], true);
    assert_eq!(expl_legal["apparent_only_three"], true);

    // Playing (7,7) succeeds as legal apparent 3x3.
    let (s, _) = json_req(
        &app,
        "POST",
        &format!("/api/games/{pid}/action"),
        Some(serde_json::json!({ "action": Action::PlaceStone { coord: Coord::new(7, 7) } })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    // Load renju-foul-defense-trap, play White (7,8), then Black (7,9) must be rejected as 3x3 foul!
    let (s, trap) = json_req(
        &app,
        "POST",
        "/api/games",
        Some(serde_json::json!({
            "profile_slug": "renju-rif",
            "mode": "practice",
            "puzzle_id": "renju-foul-defense-trap"
        })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let tid = trap["session_id"].as_str().unwrap().to_string();
    let (s, _) = json_req(
        &app,
        "POST",
        &format!("/api/games/{tid}/action"),
        Some(serde_json::json!({ "action": Action::PlaceStone { coord: Coord::new(7, 8) } })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    let (s, bad_act) = json_req(
        &app,
        "POST",
        &format!("/api/games/{tid}/action"),
        Some(serde_json::json!({ "action": Action::PlaceStone { coord: Coord::new(7, 9) } })),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert_eq!(bad_act["code"], "forbidden_move");
    assert_eq!(bad_act["explanation"]["is_legal"], false);

    // 3. Reject SGF import with missing opening/rule!
    let (s, bad_imp) = json_req(
        &app,
        "POST",
        "/api/records/import",
        Some(serde_json::json!({
            "format": "sgf",
            "content": "(;FF[4]GM[1]SZ[15];B[hh];W[hg])"
        })),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert_eq!(bad_imp["code"], "sgf_parse");

    // 4. Test opening book, multi-pv, variations, audit-log, calibration, and quick-match!
    let (s, book) = json_req(&app, "GET", "/api/openings/book", None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(book.as_array().unwrap().len() >= 4);

    let (s, mpv) = json_req(&app, "GET", &format!("/api/games/{tid}/multi-pv"), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(mpv["lines"].is_array());

    let (s, vars) = json_req(&app, "GET", &format!("/api/games/{tid}/variations"), None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(vars["tape_integrity_ok"], true);
    assert!(vars["sgf"].as_str().unwrap().contains("SZ[15]"));

    let (s, audit_log) = json_req(
        &app,
        "POST",
        &format!("/api/games/{tid}/audit-log"),
        Some(serde_json::json!({ "max_depth": 5 })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(audit_log["report"]["sha256_valid"], true);

    let (s, calib) = json_req(&app, "GET", "/api/calibration", None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(!calib["calibration"]["bins"].as_array().unwrap().is_empty());

    let (s, qm) = json_req(
        &app,
        "POST",
        "/api/arena/quick-match",
        Some(serde_json::json!({ "games": 4, "max_plies": 12, "seed": 42 })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(qm["summary"]["games_completed"], 4);

    let (s, curr) = json_req(&app, "GET", "/api/renju/curriculum", None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(curr.as_array().unwrap().len() >= 12);

    let (s, hm) = json_req(&app, "GET", &format!("/api/games/{tid}/spatial-heatmap"), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(hm["heatmap"]["hot_squares"].is_array());

    let (s, sgf) = json_req(&app, "GET", &format!("/api/games/{tid}/sgf-export"), None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(sgf["export"]["sgf_text"].as_str().unwrap().contains("SZ[15]"));

    let (s, metrics) = json_req(&app, "GET", "/api/metrics/server", None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(metrics["active_sessions"].as_u64().unwrap() >= 1);

    let (s, atlas) = json_req(&app, "GET", "/api/openings/atlas", None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(atlas.as_array().unwrap().len() >= 8);

    let (s, sw) = json_req(
        &app,
        "POST",
        "/api/arena/swiss",
        Some(serde_json::json!({ "profile_slug": "freestyle", "rounds": 2 })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(sw["games_played"], 4);
}
