use crate::auth::middleware::AuthenticatedDevice;
use crate::state::AppState;
use crate::ApiError;
use axum::{
    extract::{Query, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use jot_core::models::{Note, NoteType};
use jot_protocol::journal::*;
use serde::Deserialize;
use uuid::Uuid;

pub async fn open_journal(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Json(body): Json<OpenJournalBody>,
) -> Result<(StatusCode, Json<JournalNoteResponse>), ApiError> {
    let identity = Uuid::parse_str(&auth.0.identity_id)
        .map_err(|_| ApiError::BadRequest("bad identity id".into()))?;

    if !is_iso_date(&body.date) {
        return Err(ApiError::BadRequest("date must be YYYY-MM-DD".into()));
    }

    if let Some(existing) = state.db.find_journal_note(identity, &body.date).await? {
        return Ok((
            StatusCode::OK,
            Json(JournalNoteResponse {
                note_id: existing.id.to_string(),
                board_id: existing.board_id.to_string(),
                journal_date: body.date,
                created: false,
            }),
        ));
    }

    let board = state.db.find_or_create_journal_board(identity).await?;

    let now = Utc::now();
    let note = Note {
        id: Uuid::new_v4(),
        note_type: NoteType::Text,
        content: Vec::new(),
        thumbnail: None,
        duration_ms: None,
        color: "#FFFFFF".into(),
        board_id: board.id,
        position: 0,
        blob_key: Uuid::new_v4().to_string(),
        size: 0,
        created_at: now,
        updated_at: now,
        title: None,
        is_journal: true,
        journal_date: Some(body.date.clone()),
        schema_version: 1,
    };
    state.db.insert_note(&note).await?;

    Ok((
        StatusCode::CREATED,
        Json(JournalNoteResponse {
            note_id: note.id.to_string(),
            board_id: board.id.to_string(),
            journal_date: body.date,
            created: true,
        }),
    ))
}

#[derive(Deserialize)]
pub struct ListJournalQuery {
    pub since: Option<String>, // ISO 8601 datetime; defaults to 30 days ago
}

#[utoipa::path(
    get,
    path = "/journal",
    tag = "journal",
    security(("bearer_auth" = [])),
    params(("since" = Option<String>, Query, description = "ISO 8601 datetime; defaults to 30 days ago")),
    responses(
        (status = 200, description = "List of journal entries", body = Vec<JournalNoteResponse>),
        (status = 401, description = "Unauthorized")
    )
)]
pub async fn list_journal(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Query(q): Query<ListJournalQuery>,
) -> Result<Json<Vec<JournalNoteResponse>>, ApiError> {
    let identity = Uuid::parse_str(&auth.0.identity_id)
        .map_err(|_| ApiError::BadRequest("bad identity id".into()))?;

    let since: DateTime<Utc> = match q.since {
        Some(s) => DateTime::parse_from_rfc3339(&s)
            .map(|dt| dt.with_timezone(&Utc))
            .map_err(|_| ApiError::BadRequest("since must be ISO 8601 datetime".into()))?,
        None => Utc::now() - chrono::Duration::days(30),
    };

    let notes = state.db.list_journal_notes(identity, since).await?;
    let entries = notes
        .into_iter()
        .map(|n| JournalNoteResponse {
            note_id: n.id.to_string(),
            board_id: n.board_id.to_string(),
            journal_date: n.journal_date.unwrap_or_default(),
            created: false,
        })
        .collect();
    Ok(Json(entries))
}

fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b[0..4].iter().all(|c| c.is_ascii_digit())
        && b[5..7].iter().all(|c| c.is_ascii_digit())
        && b[8..10].iter().all(|c| c.is_ascii_digit())
}
