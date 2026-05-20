//! Bearer token extraction middleware.
//!
//! Accepts two token shapes:
//!
//! 1. **OAuth access token** — JWT signed by `AppState::oauth_jwt`, carries
//!    `sub` (identity_id), `device_id`, and a `scope` claim.
//! 2. **Legacy device JWT** — signed by `AppState::signing_key_pem`, carries
//!    `sub` (device_id) and `identity_id`. **Only accepted when
//!    `AppState::legacy_device_tokens` is `true`** (opt-in CLI flag
//!    `--legacy-device-tokens`). A warning is logged on every use so operators
//!    can track migration progress.
//!
//! Both paths yield an `AuthenticatedDevice` carrying the device claims (for
//! backward compat with all existing route handlers).
//!
//! Phase C5: default is `legacy_device_tokens = false` — new deployments only
//! accept OAuth tokens. Operators running mixed fleets can set
//! `--legacy-device-tokens` temporarily while clients migrate.

use crate::auth::{verify_token, DeviceClaims};
use crate::state::AppState;
use crate::ApiError;
use async_trait::async_trait;
use axum::{extract::FromRequestParts, http::request::Parts};
use tracing::warn;

pub struct AuthenticatedDevice(pub DeviceClaims);
pub struct OptionalDevice(pub Option<DeviceClaims>);

/// Extract Bearer token from the Authorization header.
fn bearer_token(parts: &Parts) -> Option<&str> {
    parts
        .headers
        .get("Authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
}

/// Try to validate `token` as an OAuth access token.
/// On success, return synthetic `DeviceClaims` with `sub = device_id`
/// and `identity_id = sub` (identity) — matching the shape route handlers expect.
fn try_oauth(token: &str, state: &AppState) -> Option<DeviceClaims> {
    let issuer = state.oauth_jwt.as_ref()?;
    let claims = issuer.validate(token).ok()?;
    Some(DeviceClaims {
        sub: claims.device_id.to_string(),
        identity_id: claims.sub.to_string(), // sub = identity_id in OAuth tokens
        iat: claims.iat as usize,
        exp: claims.exp as usize,
    })
}

/// Try to validate `token` as a legacy device JWT.
/// Returns `Some(claims)` only when `state.legacy_device_tokens` is enabled.
/// Emits a warning on every successful legacy validation so operators can
/// track which devices still need to migrate to OAuth.
fn try_legacy(token: &str, state: &AppState) -> Option<DeviceClaims> {
    if !state.legacy_device_tokens {
        return None;
    }
    let claims = verify_token(token, &state.verifying_key_pem).ok()?;
    warn!(
        device_id = %claims.sub,
        identity_id = %claims.identity_id,
        "deprecated device JWT used — migrate this client to OAuth \
         (suppress by removing --legacy-device-tokens once all clients updated)"
    );
    Some(claims)
}

#[async_trait]
impl FromRequestParts<AppState> for AuthenticatedDevice {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = bearer_token(parts).ok_or(ApiError::Unauthorized)?;

        // Try OAuth first; fall back to legacy device JWT only when the
        // --legacy-device-tokens flag is set (default: off in Phase C5).
        let claims = try_oauth(token, state)
            .or_else(|| try_legacy(token, state))
            .ok_or(ApiError::Unauthorized)?;

        // Reject tokens whose device no longer exists in the DB.
        let device_id = claims.sub.parse().map_err(|_| ApiError::Unauthorized)?;
        state
            .db
            .get_device(device_id)
            .await
            .map_err(|_| ApiError::Unauthorized)?
            .ok_or(ApiError::Unauthorized)?;

        Ok(AuthenticatedDevice(claims))
    }
}

#[async_trait]
impl FromRequestParts<AppState> for OptionalDevice {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        match AuthenticatedDevice::from_request_parts(parts, state).await {
            Ok(AuthenticatedDevice(claims)) => Ok(OptionalDevice(Some(claims))),
            Err(_) => Ok(OptionalDevice(None)),
        }
    }
}
