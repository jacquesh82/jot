//! `pages` domain wire types.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Serialize, ToSchema)]
pub struct TitleRow {
    pub id: String,
    pub board_id: String,
    pub title_b64: Option<String>,
    pub updated_at: String,
}

#[derive(Deserialize, ToSchema)]
pub struct CreatePageBody {
    pub title_b64: String,
    pub plaintext_title_lc: String,
    pub note_id: Option<Uuid>,
    pub blob_key: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct CreatePageResponse {
    pub note_id: String,
    pub board_id: String,
    pub created: bool,
    pub reconciled: u64,
}

#[derive(Deserialize, ToSchema)]
pub struct ReconcileTitleBody {
    pub title: String,
    pub note_id: Uuid,
}
