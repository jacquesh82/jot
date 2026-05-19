//! `invites` domain wire types.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Deserialize, ToSchema)]
pub struct CreateInviteBody {
    pub label: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct InviteResponse {
    pub token: String,
    pub label: String,
    pub created_at: String,
    pub revoked_at: Option<String>,
}
