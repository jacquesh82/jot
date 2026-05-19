use crate::auth::middleware::AuthenticatedDevice;
use crate::state::{AppState, WsEvent};
use crate::ApiError;
use axum::{extract::State, http::StatusCode, Json};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Deserialize, ToSchema)]
pub struct UpsertBody {
    pub block_id: Uuid,
    pub plaintext: String,
}

pub async fn upsert(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Json(body): Json<UpsertBody>,
) -> Result<StatusCode, ApiError> {
    let identity = Uuid::parse_str(&auth.0.identity_id)
        .map_err(|_| ApiError::BadRequest("bad identity".into()))?;
    if !state.db.embeddings_enabled(identity).await? {
        return Err(ApiError::Forbidden(
            "embeddings disabled for this identity".into(),
        ));
    }
    let mut h = Sha256::new();
    h.update(body.plaintext.as_bytes());
    let text_hash = format!("{:x}", h.finalize());
    if let Some(existing) = state.db.get_block_embedding(body.block_id).await? {
        if existing.text_hash == text_hash {
            return Ok(StatusCode::NO_CONTENT);
        }
        let _ = state.ruvector.delete(&existing.embedding_id).await;
    }
    let embedding_id = state
        .ruvector
        .embed(&body.plaintext)
        .await
        .map_err(|e| ApiError::Internal(format!("ruvector: {e}")))?;
    state
        .db
        .upsert_block_embedding(body.block_id, &embedding_id, &text_hash)
        .await?;
    let (indexed, total) = state.db.embedding_progress(identity).await?;
    let _ = state.ws_tx.send(WsEvent::EmbeddingIndexed {
        block_id: body.block_id.to_string(),
        indexed,
        total,
    });
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, ToSchema)]
pub struct StatusResponse {
    pub enabled: bool,
    pub indexed: i64,
    pub total: i64,
}

pub async fn status(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
) -> Result<Json<StatusResponse>, ApiError> {
    let identity = Uuid::parse_str(&auth.0.identity_id)
        .map_err(|_| ApiError::BadRequest("bad identity".into()))?;
    let enabled = state.db.embeddings_enabled(identity).await?;
    let (indexed, total) = state.db.embedding_progress(identity).await?;
    Ok(Json(StatusResponse {
        enabled,
        indexed,
        total,
    }))
}

#[derive(Deserialize, ToSchema)]
pub struct EnableBody {
    pub enabled: bool,
}

pub async fn set_enabled(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Json(body): Json<EnableBody>,
) -> Result<StatusCode, ApiError> {
    let identity = Uuid::parse_str(&auth.0.identity_id)
        .map_err(|_| ApiError::BadRequest("bad identity".into()))?;
    state
        .db
        .set_embeddings_enabled(identity, body.enabled)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn reindex(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
) -> Result<StatusCode, ApiError> {
    let identity = Uuid::parse_str(&auth.0.identity_id)
        .map_err(|_| ApiError::BadRequest("bad identity".into()))?;
    let (indexed, total) = state.db.embedding_progress(identity).await?;
    let _ = state.ws_tx.send(WsEvent::EmbeddingIndexed {
        block_id: "*".into(),
        indexed,
        total,
    });
    Ok(StatusCode::ACCEPTED)
}
