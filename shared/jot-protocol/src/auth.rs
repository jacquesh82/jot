//! `auth` domain wire types.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Deserialize, ToSchema)]
pub struct RegisterIdentityBody {
    pub uuid: String,
    pub pseudo: String,
    pub avatar: String,
}

#[derive(Deserialize, ToSchema)]
pub struct RegisterDeviceBody {
    pub device_id: String,
    pub identity_id: String,
    pub pub_key_x25519: String,
    pub pub_key_ed25519: String,
    pub name: String,
}

#[derive(Serialize, ToSchema)]
pub struct RegisterDeviceResponse {
    pub token: String,
}
