use crate::auth::{make_claims, sign_token};
use crate::state::AppState;
use crate::ApiError;
use axum::{extract::State, Json};
use chrono::Utc;
use jot_core::models::{Board, Device};
use jot_protocol::register::*;
use uuid::Uuid;

/// Validate registration prerequisites (open_registration or invite token) and
/// create a fresh identity + device + default board. Returns the new IDs.
///
/// Shared by `POST /register` (legacy device JWT) and `POST /oauth/signup`
/// (OAuth access+refresh) so both surfaces stay in sync.
pub async fn create_user(
    state: &AppState,
    body: &RegisterBody,
) -> Result<(Uuid, Uuid), ApiError> {
    if !state.open_registration {
        match &body.invite_token {
            None => return Err(ApiError::Forbidden("invite_required".to_string())),
            Some(tok) => {
                let invite = state
                    .db
                    .get_invite_token(tok)
                    .await
                    .map_err(|e| ApiError::Internal(e.to_string()))?
                    .ok_or_else(|| ApiError::Forbidden("invalid_invite".to_string()))?;
                if invite.revoked_at.is_some() {
                    return Err(ApiError::Forbidden("invite_revoked".to_string()));
                }
            }
        }
    }

    let identity_id = Uuid::new_v4();
    let device_id = Uuid::new_v4();
    let friendly_name = format!("user-{}", &identity_id.to_string()[..8]);

    state
        .db
        .insert_identity(&identity_id.to_string(), &friendly_name)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    let device = Device {
        id: device_id,
        identity_id,
        pub_key_x25519: String::new(),
        pub_key_ed25519: String::new(),
        name: "web".to_string(),
        last_seen: Utc::now(),
    };
    state
        .db
        .insert_device(&device)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    let default_board = Board {
        id: Uuid::new_v4(),
        identity_id,
        name: "Notes".to_string(),
        position: 0,
        created_at: Utc::now(),
    };
    state
        .db
        .insert_board(&default_board)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    Ok((identity_id, device_id))
}

#[utoipa::path(
    post,
    path = "/register",
    tag = "auth",
    request_body = RegisterBody,
    responses(
        (status = 200, description = "Identity and device created", body = RegisterResponse),
        (status = 403, description = "Invite required or invalid")
    )
)]
pub async fn register(
    State(state): State<AppState>,
    Json(body): Json<RegisterBody>,
) -> Result<Json<RegisterResponse>, ApiError> {
    let (identity_id, device_id) = create_user(&state, &body).await?;

    let claims = make_claims(&device_id.to_string(), &identity_id.to_string());
    let jwt = sign_token(&claims, &state.signing_key_pem)
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    Ok(Json(RegisterResponse {
        jwt,
        identity_id: identity_id.to_string(),
        device_id: device_id.to_string(),
    }))
}
