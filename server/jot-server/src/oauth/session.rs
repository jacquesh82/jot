//! Minimal stateless session for the OAuth consent flow.
//!
//! `POST /login` accepts `{"device_token": "<jwt>"}`, validates it against the
//! existing device-JWT key, and returns a `Set-Cookie: jot_session=<hmac_jwt>`
//! (1-hour TTL). No server-side session store — everything is in the cookie.
//!
//! The cookie is then presented to `GET /oauth/authorize`, which extracts
//! `ConsentUser` from it via the `SessionUser` axum extractor.

use api::{auth::verify_token, ApiError, AppState};
use axum::{
    extract::State,
    http::{header, HeaderMap},
    response::IntoResponse,
    Json,
};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Claims stored inside the session cookie JWT.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SessionClaims {
    pub identity_id: Uuid,
    pub device_id: Uuid,
    pub exp: i64,
}

/// Axum extractor: reads the `jot_session` cookie and validates it.
pub struct SessionUser(pub SessionClaims);

/// Per-process session HMAC key (HS256). Regenerated on restart — sessions
/// survive only as long as the server process, which is fine for the
/// consent-page flow.
static SESSION_KEY: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();

fn session_key() -> &'static [u8] {
    SESSION_KEY.get_or_init(|| {
        let mut k = vec![0u8; 32];
        rand::thread_rng().fill_bytes(&mut k);
        k
    })
}

fn issue_session_cookie(identity_id: Uuid, device_id: Uuid) -> anyhow::Result<String> {
    let exp = (Utc::now() + Duration::hours(1)).timestamp();
    let claims = SessionClaims {
        identity_id,
        device_id,
        exp,
    };
    let key = EncodingKey::from_secret(session_key());
    let token = encode(&Header::new(Algorithm::HS256), &claims, &key)?;
    Ok(token)
}

pub fn decode_session_cookie(token: &str) -> anyhow::Result<SessionClaims> {
    let key = DecodingKey::from_secret(session_key());
    let mut v = Validation::new(Algorithm::HS256);
    v.validate_exp = true;
    let data = decode::<SessionClaims>(token, &key, &v)?;
    Ok(data.claims)
}

// ─── Extractor ───────────────────────────────────────────────────────────────

#[async_trait::async_trait]
impl axum::extract::FromRequestParts<AppState> for SessionUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        _state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let cookie_hdr = parts
            .headers
            .get(header::COOKIE)
            .and_then(|v| v.to_str().ok())
            .ok_or(ApiError::Unauthorized)?;

        let token = cookie_hdr
            .split(';')
            .find_map(|kv| {
                let kv = kv.trim();
                kv.strip_prefix("jot_session=")
            })
            .ok_or(ApiError::Unauthorized)?;

        let claims = decode_session_cookie(token).map_err(|_| ApiError::Unauthorized)?;
        Ok(SessionUser(claims))
    }
}

// ─── Handler ─────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct LoginRequest {
    pub device_token: String,
}

pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<impl IntoResponse, ApiError> {
    // Validate the legacy device JWT.
    let device_claims = verify_token(&req.device_token, &state.verifying_key_pem)?;
    let device_id: Uuid = device_claims
        .sub
        .parse()
        .map_err(|_| ApiError::Unauthorized)?;
    let identity_id: Uuid = device_claims
        .identity_id
        .parse()
        .map_err(|_| ApiError::Unauthorized)?;

    let cookie_token = issue_session_cookie(identity_id, device_id)
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    let cookie_value = format!(
        "jot_session={}; HttpOnly; SameSite=Lax; Path=/; Max-Age=3600",
        cookie_token
    );

    let mut headers = HeaderMap::new();
    headers.insert(
        header::SET_COOKIE,
        cookie_value
            .parse()
            .map_err(|_| ApiError::Internal("cookie header".into()))?,
    );
    Ok((headers, Json(serde_json::json!({ "ok": true }))))
}
