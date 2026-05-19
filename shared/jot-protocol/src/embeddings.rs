//! `embeddings` domain wire types.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Deserialize, ToSchema)]
pub struct UpsertBody {
    pub block_id: Uuid,
    pub plaintext: String,
}

#[derive(Serialize, ToSchema)]
pub struct StatusResponse {
    pub enabled: bool,
    pub indexed: i64,
    pub total: i64,
}

#[derive(Deserialize, ToSchema)]
pub struct EnableBody {
    pub enabled: bool,
}
