//! `boards` domain wire types.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Serialize, Deserialize, ToSchema)]
pub struct CreateBoardBody {
    pub name: String,
    pub position: Option<i32>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct PatchBoardBody {
    pub name: Option<String>,
    pub position: Option<i32>,
}

#[derive(Deserialize, ToSchema)]
pub struct ReorderItem {
    pub note_id: Uuid,
    pub position: i32,
}

#[derive(Debug, Serialize, Deserialize, ToSchema, Default)]
pub struct BoardResponse {
    pub id: String,
    pub identity_id: String,
    pub name: String,
    pub position: i32,
    pub created_at: String,
}
