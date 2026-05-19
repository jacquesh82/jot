//! `devices` domain wire types.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Serialize, ToSchema)]
pub struct DeviceResponse {
    pub id: String,
    pub name: String,
    pub pub_key_ed25519: String,
    pub last_seen: String,
}

#[derive(Deserialize, ToSchema)]
pub struct RenameBody {
    pub name: String,
}
