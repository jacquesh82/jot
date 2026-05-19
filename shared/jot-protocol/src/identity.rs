//! `identity` domain wire types.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Serialize, ToSchema)]
pub struct IdentityResponse {
    pub id: String,
    pub friendly_name: String,
    /// Hex-encoded X25519 public key, if registered
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_key_x25519: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct RegisterPubkeyBody {
    /// Hex-encoded 32-byte X25519 public key
    pub public_key_x25519: String,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateNameBody {
    /// 1–40 characters, must be unique across all identities
    pub friendly_name: String,
}

#[derive(Serialize, ToSchema)]
pub struct PrivkeyResponse {
    /// Hex-encoded raw 32-byte X25519 private key — only served to authenticated clients of this local server.
    pub private_key_x25519: String,
}
