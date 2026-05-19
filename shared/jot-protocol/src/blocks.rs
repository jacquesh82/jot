//! `blocks` domain wire types.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, ToSchema, Default)]
pub struct BlockDto {
    pub id: String,
    pub note_id: String,
    pub parent_block_id: Option<String>,
    pub position: f64,
    pub block_type: String,
    /// Base64-encoded content bytes.
    pub content: String,
    /// Base64-encoded metadata bytes, if any.
    pub metadata: Option<String>,
    pub collapsed: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct CreateBlockBody {
    pub parent_id: Option<Uuid>,
    pub position: Option<f64>,
    pub block_type: String,
    pub content_b64: String,
    pub metadata_b64: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct PatchBlockBody {
    pub block_type: Option<String>,
    pub content_b64: Option<String>,
    pub metadata_b64: Option<String>,
    pub collapsed: Option<bool>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct MoveBlockBody {
    pub new_parent_id: Option<Uuid>,
    pub new_position: f64,
}

#[derive(Deserialize, ToSchema)]
pub struct PutLinksBody {
    pub links: Vec<LinkInput>,
}

#[derive(Deserialize, ToSchema)]
pub struct LinkInput {
    pub target_kind: String,
    pub target_id: String,
    pub link_kind: String,
}

#[derive(Serialize, ToSchema)]
pub struct VersionDto {
    pub id: String,
    pub block_id: String,
    pub block_type: String,
    pub content_b64: String,
    pub metadata_b64: Option<String>,
    pub created_at: String,
}

#[derive(Serialize, ToSchema)]
pub struct BlockCommentDto {
    pub id: String,
    pub block_id: String,
    pub author_id: String,
    pub content_b64: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateCommentBody {
    pub content_b64: String,
}

#[derive(Serialize, ToSchema)]
pub struct BlockPermissionDto {
    pub identity_id: String,
    pub permission: String,
    pub created_at: String,
}

#[derive(Deserialize, ToSchema)]
pub struct SetBlockPermissionBody {
    pub identity_id: Uuid,
    /// "read" | "write" | "delete"
    pub permission: String,
}
