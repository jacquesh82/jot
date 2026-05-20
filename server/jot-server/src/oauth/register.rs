//! `POST /oauth/register` — RFC 7591 Dynamic Client Registration.
use api::{ApiError, AppState};
use auth::register::{RegisterRequest, RegisterResponse};
use axum::{extract::State, Json};
use storage::oauth::insert_client;

pub async fn handler(
    State(state): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> Result<Json<RegisterResponse>, ApiError> {
    let outcome = auth::register::register(req).map_err(|e| ApiError::BadRequest(e.to_string()))?;
    insert_client(&state.db, &outcome.stored)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(Json(outcome.response))
}
