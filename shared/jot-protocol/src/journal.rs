//! `journal` domain wire types.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Deserialize, ToSchema)]
pub struct OpenJournalBody {
    pub date: String, // YYYY-MM-DD
}

#[derive(Debug, Serialize, ToSchema, Default)]
pub struct JournalNoteResponse {
    pub note_id: String,
    pub board_id: String,
    pub journal_date: String,
    pub created: bool,
}
