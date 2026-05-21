//! `POST /oauth/signup` — create a new identity and immediately issue an
//! OAuth access + refresh token bound to a DCR-registered client.
//!
//! Replaces the SPA's old `POST /register` → legacy device JWT path, which is
//! incompatible with `--legacy-device-tokens=off`. CLI and other surfaces that
//! still need a device JWT keep using `/register`.
use api::{routes::register::create_user, ApiError, AppState};
use axum::{extract::State, Json};
use chrono::{Duration, Utc};
use jot_protocol::register::RegisterBody;
use serde::{Deserialize, Serialize};
use storage::oauth::{find_client, save_refresh, StoredRefreshToken};

#[derive(Debug, Deserialize)]
pub struct SignupRequest {
    pub client_id: String,
    pub invite_token: Option<String>,
    pub scope: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SignupResponse {
    pub access_token: String,
    pub token_type: &'static str,
    pub expires_in: i64,
    pub refresh_token: String,
    pub scope: String,
    pub identity_id: String,
    pub device_id: String,
}

pub async fn handler(
    State(state): State<AppState>,
    Json(req): Json<SignupRequest>,
) -> Result<Json<SignupResponse>, ApiError> {
    let jwt = state
        .oauth_jwt
        .as_ref()
        .ok_or_else(|| ApiError::Internal("OAuth JWT issuer not configured".into()))?;

    let client = find_client(&state.db, &req.client_id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .ok_or_else(|| ApiError::BadRequest("unknown client_id".into()))?;

    let scope = req.scope.unwrap_or_else(|| client.scope.clone());

    let (identity_id, device_id) = create_user(
        &state,
        &RegisterBody {
            invite_token: req.invite_token,
        },
    )
    .await?;

    let (access_token, exp) = jwt
        .issue(
            identity_id,
            device_id,
            req.client_id.clone(),
            scope.clone(),
        )
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    let refresh_id = auth::refresh::new_id();
    save_refresh(
        &state.db,
        &StoredRefreshToken {
            token_id: refresh_id,
            client_id: req.client_id.clone(),
            identity_id,
            device_id,
            scope: scope.clone(),
            expires_at: Utc::now() + Duration::days(30),
            revoked_at: None,
        },
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;

    let expires_in = (exp - Utc::now()).num_seconds().max(0);
    Ok(Json(SignupResponse {
        access_token,
        token_type: "Bearer",
        expires_in,
        refresh_token: refresh_id.to_string(),
        scope,
        identity_id: identity_id.to_string(),
        device_id: device_id.to_string(),
    }))
}
