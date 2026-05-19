//! `board_keys` domain wire types.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Deserialize, ToSchema)]
pub struct PutBekBody {
    /// Hex-encoded BEK encrypted for the recipient with ECDH(owner_priv, recipient_pub)→HKDF→AES-GCM
    pub encrypted_bek: String,
}

#[derive(Serialize, ToSchema)]
pub struct GetBekResponse {
    /// Hex-encoded encrypted BEK
    pub encrypted_bek: String,
    /// Hex-encoded X25519 public key of the board owner (needed to derive the ECDH wrap key)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_pubkey_x25519: Option<String>,
}
