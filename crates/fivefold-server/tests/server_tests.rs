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
}
