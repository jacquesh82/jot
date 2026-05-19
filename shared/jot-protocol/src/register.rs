//! `register` domain wire types.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Deserialize, ToSchema)]
pub struct RegisterBody {
    /// Invite token (required unless server runs with --open-registration)
    pub invite_token: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct RegisterResponse {
    pub jwt: String,
    pub identity_id: String,
    pub device_id: String,
}
