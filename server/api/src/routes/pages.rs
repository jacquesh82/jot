use crate::auth::middleware::AuthenticatedDevice;
use crate::state::{AppState, WsEvent};
use crate::ApiError;
use axum::{extract::State, http::StatusCode, Json};
use base64::Engine;
use chrono::Utc;
use jot_core::models::{Note, NoteType};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Serialize, ToSchema)]
pub struct TitleRow {
    pub id: String,
    pub board_id: String,
    pub title_b64: Option<String>,
    pub updated_at: String,
}

pub async fn list_titles(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
) -> Result<Json<Vec<TitleRow>>, ApiError> {
    let identity = Uuid::parse_str(&auth.0.identity_id)
        .map_err(|_| ApiError::BadRequest("bad identity id".into()))?;
    let rows = state.db.list_titles_for_identity(identity).await?;
    let b64 = base64::engine::general_purpose::STANDARD;
    Ok(Json(
        rows.into_iter()
            .map(|r| TitleRow {
                id: r.id.to_string(),
                board_id: r.board_id.to_string(),
                title_b64: r.title.as_deref().map(|t| b64.encode(t)),
                updated_at: r.updated_at,
            })
            .collect(),
    ))
}

#[derive(Deserialize, ToSchema)]
pub struct CreatePageBody {
    pub title_b64: String,
    pub plaintext_title_lc: String,
    pub note_id: Option<Uuid>,
    pub blob_key: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct CreatePageResponse {
    pub note_id: String,
    pub board_id: String,
    pub created: bool,
    pub reconciled: u64,
}

pub async fn create_page(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Json(body): Json<CreatePageBody>,
) -> Result<(StatusCode, Json<CreatePageResponse>), ApiError> {
    let identity = Uuid::parse_str(&auth.0.identity_id)
        .map_err(|_| ApiError::BadRequest("bad identity id".into()))?;

    let board = state.db.find_or_create_pages_board(identity).await?;
    let note_id = body.note_id.unwrap_or_else(Uuid::new_v4);
    let blob_key = body.blob_key.unwrap_or_else(|| Uuid::new_v4().to_string());
    let b64 = base64::engine::general_purpose::STANDARD;
    let title_bytes = b64
        .decode(&body.title_b64)
        .map_err(|_| ApiError::BadRequest("invalid title_b64".into()))?;

    let now = Utc::now();
    let note = Note {
        id: note_id,
        note_type: NoteType::Text,
        content: Vec::new(),
        thumbnail: None,
        duration_ms: None,
        color: "#FFFFFF".into(),
        board_id: board.id,
        position: 0,
        blob_key,
        size: 0,
        created_at: now,
        updated_at: now,
        title: Some(title_bytes),
        is_journal: false,
        journal_date: None,
        schema_version: 1,
    };
    state.db.insert_note(&note).await?;

    let reconciled = state
        .db
        .reconcile_unresolved_page_refs(&body.plaintext_title_lc, note_id)
        .await?;
    if reconciled > 0 {
        let _ = state.ws_tx.send(WsEvent::PageResolved {
            title: body.plaintext_title_lc.clone(),
            note_id: note_id.to_string(),
        });
    }

    Ok((
        StatusCode::CREATED,
        Json(CreatePageResponse {
            note_id: note_id.to_string(),
            board_id: board.id.to_string(),
            created: true,
            reconciled,
        }),
    ))
}

#[derive(Deserialize, ToSchema)]
pub struct ReconcileTitleBody {
    pub title: String,
    pub note_id: Uuid,
}

pub async fn reconcile_title(
    State(state): State<AppState>,
    _auth: AuthenticatedDevice,
    Json(body): Json<ReconcileTitleBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let n = state
        .db
        .reconcile_unresolved_page_refs(&body.title, body.note_id)
        .await?;
    let _ = state.ws_tx.send(WsEvent::PageResolved {
        title: body.title.clone(),
        note_id: body.note_id.to_string(),
    });
    Ok(Json(serde_json::json!({ "reconciled": n })))
}
