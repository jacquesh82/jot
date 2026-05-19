//! `shares` domain wire types.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Deserialize, ToSchema)]
pub struct PutDekBody {
    /// Hex-encoded encrypted DEK (nonce || ciphertext)
    pub encrypted_dek: String,
}

#[derive(Serialize, Deserialize, ToSchema, Default)]
pub struct DekResponse {
    /// Hex-encoded encrypted DEK (nonce || ciphertext)
    pub encrypted_dek: String,
    /// Hex-encoded X25519 public key of the note owner (needed by recipient to derive wrap key)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_pubkey_x25519: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct ShareEntry {
    pub shared_with_id: String,
    pub shared_with_name: Option<String>,
    pub created_at: String,
    /// Permission level: "read" | "write" | "delete"
    pub permission: String,
    /// Hex-encoded X25519 public key of the recipient (needed by owner for DEK rotation)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_key_x25519: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct ShareBody {
    /// Target identity UUID or friendly name
    pub target: String,
    /// Hex-encoded DEK re-encrypted for the recipient with ECDH(owner_priv, recipient_pub)→HKDF
    pub encrypted_dek_for_recipient: Option<String>,
    /// Permission level granted to the recipient: "read" | "write" | "delete" (default: "read")
    pub permission: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct SharedNoteEntry {
    pub note_id: String,
    pub note_type: String,
    pub board_id: String,
    pub owner_identity_id: String,
    pub owner_friendly_name: Option<String>,
    /// Plaintext snippet stored by the owner (may be absent for old notes)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
}
