//! End-to-end happy-path test for the backlinks / page-ref lifecycle.
//!
//! Exercises board → note → block → unresolved page_ref → page creation
//! (with reconciliation) → backlinks visibility through the real axum Router
//! via `tower::ServiceExt::oneshot`.

use api::auth::{make_claims, sign_token};
use api::{build_router, AppState};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use axum::Router;
use base64::Engine;
use chrono::Utc;
use ed25519_dalek::pkcs8::spki::EncodePublicKey;
use ed25519_dalek::pkcs8::EncodePrivateKey;
use ed25519_dalek::SigningKey;
use http_body_util::BodyExt;
use jot_core::models::Device;
use rand::rngs::OsRng;
use serde_json::{json, Value};
use std::sync::Arc;
use storage::{Db, LocalStore};
use tempfile::tempdir;
use tower::ServiceExt;
use uuid::Uuid;

// ─── Bootstrap ────────────────────────────────────────────────────────────────

async fn boot() -> (Router, AppState) {
    let db = Db::connect("sqlite::memory:").await.unwrap();
    db.migrate().await.unwrap();
    let dir = Box::leak(Box::new(tempdir().unwrap()));
    let blobs = Arc::new(LocalStore::new(dir.path()));
    let signing_key = SigningKey::generate(&mut OsRng);
    let verifying_key = signing_key.verifying_key();
    let signing_pem = signing_key
        .to_pkcs8_pem(Default::default())
        .unwrap()
        .to_string();
    let verifying_pem = verifying_key.to_public_key_pem(Default::default()).unwrap();
    let state = AppState::new(db, blobs, signing_pem, verifying_pem, [0u8; 32])
        .with_legacy_device_tokens(true);
    let router = build_router(state.clone());
    (router, state)
}

async fn make_token(state: &AppState) -> String {
    let device_id = Uuid::new_v4();
    let identity_id = Uuid::new_v4();
    let device = Device {
        id: device_id,
        identity_id,
        pub_key_x25519: String::new(),
        pub_key_ed25519: String::new(),
        name: "e2e-device".to_string(),
        last_seen: Utc::now(),
    };
    state.db.insert_device(&device).await.unwrap();
    state
        .db
        .insert_identity(
            &identity_id.to_string(),
            &format!("u-{}", &identity_id.to_string()[..8]),
        )
        .await
        .unwrap();
    let claims = make_claims(&device_id.to_string(), &identity_id.to_string());
    sign_token(&claims, &state.signing_key_pem).unwrap()
}

// ─── HTTP helpers ─────────────────────────────────────────────────────────────

async fn req(
    app: Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
    token: Option<&str>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if body.is_some() {
        builder = builder.header("content-type", "application/json");
    }
    if let Some(t) = token {
        builder = builder.header("authorization", format!("Bearer {t}"));
    }
    let body = match body {
        Some(v) => Body::from(serde_json::to_vec(&v).unwrap()),
        None => Body::empty(),
    };
    let resp = app.oneshot(builder.body(body).unwrap()).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let value: Value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, value)
}

fn b64(s: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(s.as_bytes())
}

// ─── The test ─────────────────────────────────────────────────────────────────

#[tokio::test]
async fn backlinks_full_lifecycle() {
    let (app, state) = boot().await;
    let token = make_token(&state).await;

    // 1. Create a board
    let (status, body) = req(
        app.clone(),
        Method::POST,
        "/boards",
        Some(json!({ "name": "Backlinks Board" })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "create board: {body}");
    let board_id = body["id"].as_str().unwrap().to_string();

    // 2. Create a text note on that board
    let (status, body) = req(
        app.clone(),
        Method::POST,
        "/notes",
        Some(json!({
            "note_type": "text",
            "board_id": board_id,
            "blob_key": Uuid::new_v4().to_string(),
            "size": 0,
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "create note: {body}");
    let note_id = body["id"].as_str().unwrap().to_string();

    // 3. Create a block under that note
    let (status, body) = req(
        app.clone(),
        Method::POST,
        &format!("/notes/{note_id}/blocks"),
        Some(json!({
            "block_type": "text",
            "content_b64": b64("see [[idée]] for details"),
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "create block: {body}");
    let block_id = body["id"].as_str().unwrap().to_string();

    // 4. Attach an unresolved page_ref link to the block (target_id = title lowercase)
    let (status, _) = req(
        app.clone(),
        Method::PUT,
        &format!("/blocks/{block_id}/links"),
        Some(json!({
            "links": [
                {
                    "target_kind": "note",
                    "target_id": "idée",
                    "link_kind": "page_ref_unresolved"
                }
            ]
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // 5. Create the page with the matching plaintext title → reconciliation kicks in
    let (status, body) = req(
        app.clone(),
        Method::POST,
        "/pages",
        Some(json!({
            "title_b64": b64("idée"),
            "plaintext_title_lc": "idée",
        })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "create page: {body}");
    assert_eq!(body["created"].as_bool().unwrap(), true);
    assert_eq!(body["reconciled"].as_u64().unwrap(), 1);
    let page_board_id = body["board_id"].as_str().unwrap().to_string();
    assert!(
        Uuid::parse_str(&page_board_id).is_ok(),
        "board_id must be a uuid: {page_board_id}"
    );
    let page_id = body["note_id"].as_str().unwrap().to_string();

    // 6. The page now has one backlink from the original block
    let (status, body) = req(
        app.clone(),
        Method::GET,
        &format!("/notes/{page_id}/backlinks"),
        None,
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let backs = body.as_array().unwrap();
    assert_eq!(backs.len(), 1, "expected 1 backlink, got {body}");
    assert_eq!(backs[0]["source_block_id"].as_str().unwrap(), block_id);

    // 7. Re-running reconcile on the same title is idempotent → 0
    let (status, body) = req(
        app.clone(),
        Method::POST,
        "/links/reconcile-title",
        Some(json!({ "title": "idée", "note_id": page_id })),
        Some(&token),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "reconcile-title: {body}");
    assert_eq!(body["reconciled"].as_u64().unwrap(), 0);

    // 8. The page appears in the titles list
    let (status, body) = req(app, Method::GET, "/notes/titles", None, Some(&token)).await;
    assert_eq!(status, StatusCode::OK);
    let titles = body.as_array().unwrap();
    assert!(
        titles
            .iter()
            .any(|t| t["id"].as_str() == Some(page_id.as_str())),
        "page id {page_id} must appear in titles list: {body}"
    );
}
