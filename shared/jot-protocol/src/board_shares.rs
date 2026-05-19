//! `board_shares` domain wire types.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Deserialize, ToSchema)]
pub struct ShareBoardBody {
    /// Target identity UUID or friendly name
    pub target: String,
}

#[derive(Serialize, ToSchema)]
pub struct BoardShareResponse {
    pub shared_with_id: String,
    pub shared_with_name: Option<String>,
    pub created_at: String,
}

#[derive(Serialize, ToSchema)]
pub struct SharedBoardResponse {
    pub board_id: String,
    pub board_name: String,
    pub owner_identity_id: String,
    pub owner_friendly_name: Option<String>,
}
