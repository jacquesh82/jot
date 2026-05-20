//! `POST /oauth/token` — authorization_code and refresh_token grants.
use api::{ApiError, AppState};
use axum::{extract::State, Form, Json};
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use storage::oauth::{self, StoredRefreshToken};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct TokenRequest {
    pub grant_type: String,
    // authorization_code fields
    pub code: Option<String>,
    pub redirect_uri: Option<String>,
    pub client_id: Option<String>,
    pub code_verifier: Option<String>,
    // refresh_token fields
    pub refresh_token: Option<String>,
    pub scope: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub token_type: &'static str,
    pub expires_in: i64,
    pub refresh_token: String,
    pub scope: String,
}

pub async fn handler(
    State(state): State<AppState>,
    Form(req): Form<TokenRequest>,
) -> Result<Json<TokenResponse>, ApiError> {
    let jwt = state
        .oauth_jwt
        .as_ref()
        .ok_or_else(|| ApiError::Internal("OAuth JWT issuer not configured".into()))?;

    match req.grant_type.as_str() {
        "authorization_code" => {
            let code = req
                .code
                .ok_or_else(|| ApiError::BadRequest("missing code".into()))?;
            let redirect_uri = req
                .redirect_uri
                .ok_or_else(|| ApiError::BadRequest("missing redirect_uri".into()))?;
            let client_id = req
                .client_id
                .ok_or_else(|| ApiError::BadRequest("missing client_id".into()))?;
            let verifier = req
                .code_verifier
                .ok_or_else(|| ApiError::BadRequest("missing code_verifier".into()))?;

            let stored = oauth::consume_auth_code(&state.db, &code)
                .await
                .map_err(|e| ApiError::Internal(e.to_string()))?
                .ok_or_else(|| ApiError::BadRequest("invalid_grant".into()))?;

            if stored.consumed {
                return Err(ApiError::BadRequest(
                    "invalid_grant: code already used".into(),
                ));
            }
            if stored.client_id != client_id {
                return Err(ApiError::BadRequest(
                    "invalid_grant: client mismatch".into(),
                ));
            }
            if stored.redirect_uri != redirect_uri {
                return Err(ApiError::BadRequest(
                    "invalid_grant: redirect_uri mismatch".into(),
                ));
            }
            if Utc::now() > stored.expires_at {
                return Err(ApiError::BadRequest("invalid_grant: code expired".into()));
            }
            if !auth::pkce::verify_s256(&verifier, &stored.code_challenge) {
                return Err(ApiError::BadRequest(
                    "invalid_grant: PKCE verification failed".into(),
                ));
            }

            issue_tokens(
                &state,
                jwt,
                &client_id,
                stored.identity_id,
                stored.device_id,
                &stored.scope,
            )
            .await
        }

        "refresh_token" => {
            let refresh_token_str = req
                .refresh_token
                .ok_or_else(|| ApiError::BadRequest("missing refresh_token".into()))?;
            let client_id = req
                .client_id
                .ok_or_else(|| ApiError::BadRequest("missing client_id".into()))?;

            let token_id = Uuid::parse_str(&refresh_token_str)
                .map_err(|_| ApiError::BadRequest("invalid refresh_token format".into()))?;

            let stored = oauth::find_refresh(&state.db, token_id)
                .await
                .map_err(|e| ApiError::Internal(e.to_string()))?
                .ok_or_else(|| ApiError::BadRequest("invalid_grant".into()))?;

            if stored.client_id != client_id {
                return Err(ApiError::BadRequest(
                    "invalid_grant: client mismatch".into(),
                ));
            }
            if stored.revoked_at.is_some() {
                return Err(ApiError::BadRequest("invalid_grant: token revoked".into()));
            }
            if Utc::now() > stored.expires_at {
                return Err(ApiError::BadRequest(
                    "invalid_grant: refresh_token expired".into(),
                ));
            }

            let new_scope = req.scope.unwrap_or_else(|| stored.scope.clone());
            issue_tokens_rotating(&state, jwt, &stored, &new_scope).await
        }

        other => Err(ApiError::BadRequest(format!(
            "unsupported grant_type: {other}"
        ))),
    }
}

async fn issue_tokens(
    state: &AppState,
    jwt: &auth::jwt::JwtIssuer,
    client_id: &str,
    identity_id: Uuid,
    device_id: Uuid,
    scope: &str,
) -> Result<Json<TokenResponse>, ApiError> {
    let (access, exp) = jwt
        .issue(
            identity_id,
            device_id,
            client_id.to_string(),
            scope.to_string(),
        )
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    let refresh_id = auth::refresh::new_id();
    oauth::save_refresh(
        &state.db,
        &StoredRefreshToken {
            token_id: refresh_id,
            client_id: client_id.to_string(),
            identity_id,
            device_id,
            scope: scope.to_string(),
            expires_at: Utc::now() + Duration::days(30),
            revoked_at: None,
        },
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;

    let expires_in = (exp - Utc::now()).num_seconds().max(0);
    Ok(Json(TokenResponse {
        access_token: access,
        token_type: "Bearer",
        expires_in,
        refresh_token: refresh_id.to_string(),
        scope: scope.to_string(),
    }))
}

async fn issue_tokens_rotating(
    state: &AppState,
    jwt: &auth::jwt::JwtIssuer,
    old: &StoredRefreshToken,
    new_scope: &str,
) -> Result<Json<TokenResponse>, ApiError> {
    let new_refresh_id = auth::refresh::new_id();
    let new_refresh = StoredRefreshToken {
        token_id: new_refresh_id,
        client_id: old.client_id.clone(),
        identity_id: old.identity_id,
        device_id: old.device_id,
        scope: new_scope.to_string(),
        expires_at: Utc::now() + Duration::days(30),
        revoked_at: None,
    };

    oauth::rotate_refresh(&state.db, old.token_id, &new_refresh)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    let (access, exp) = jwt
        .issue(
            old.identity_id,
            old.device_id,
            old.client_id.clone(),
            new_scope.to_string(),
        )
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    let expires_in = (exp - Utc::now()).num_seconds().max(0);
    Ok(Json(TokenResponse {
        access_token: access,
        token_type: "Bearer",
        expires_in,
        refresh_token: new_refresh_id.to_string(),
        scope: new_scope.to_string(),
    }))
}
