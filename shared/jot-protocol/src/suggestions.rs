//! `suggestions` domain wire types.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Deserialize, ToSchema)]
pub struct RelatedQuery {
    pub note_id: Option<Uuid>,
    pub tag: Option<String>,
    pub top_k: Option<usize>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SuggestionHit {
    pub block_id: String,
    pub source_note_id: String,
    pub score: f32,
    pub snippet_b64: String,
}
