//! `POST /oauth/revoke` — RFC 7009 token revocation.
//!
//! Access tokens are short-lived JWTs — we don't track them.
//! Only refresh tokens (UUID) are revoked here.
use api::{ApiError, AppState};
use axum::{extract::State, http::StatusCode, Form};
use serde::Deserialize;
use uuid::Uuid;

#[derive(Deserialize)]
pub struct RevokeRequest {
    pub token: String,
    #[allow(dead_code)]
    pub token_type_hint: Option<String>,
}

pub async fn handler(
    State(state): State<AppState>,
    Form(req): Form<RevokeRequest>,
) -> Result<StatusCode, ApiError> {
    // Best-effort: parse as UUID and revoke if found.
    if let Ok(id) = Uuid::parse_str(&req.token) {
        storage::oauth::revoke_refresh(&state.db, id).await.ok();
    }
    // RFC 7009 §2.2: always return 200 even if token is unknown.
    Ok(StatusCode::OK)
}
