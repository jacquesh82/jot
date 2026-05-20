//! `notes` domain wire types.

use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Serialize, Deserialize, IntoParams, ToSchema)]
pub struct NotesQuery {
    pub board_id: Uuid,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct CreateNoteBody {
    /// "text" | "voice" | "image"
    pub note_type: String,
    pub color: Option<String>,
    pub board_id: Uuid,
    pub position: Option<i32>,
    pub blob_key: String,
    pub size: i64,
    /// Plaintext first-line preview (client-side excerpt, max ~80 chars)
    pub snippet: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct PatchNoteBody {
    pub position: Option<i32>,
    pub color: Option<String>,
    pub snippet: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema, Default)]
pub struct NoteMetadata {
    pub id: String,
    /// "text" | "voice" | "image"
    pub note_type: String,
    pub color: String,
    pub board_id: String,
    pub position: i32,
    pub blob_key: String,
    pub size: i64,
    pub created_at: String,
    pub updated_at: String,
    /// Present and true when this note has been shared with at least one identity
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub shared: bool,
    /// Plaintext first-line preview stored by the client at write time
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
    /// True when the note blob is E2E encrypted (a DEK exists for the caller)
    pub encrypted: bool,
    /// Block schema version: 0 = legacy single blob, 1 = block-structured
    pub schema_version: i32,
    /// Encrypted note title (base64). None when no title is set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_b64: Option<String>,
    /// True when this note belongs to the user's journal board.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_journal: bool,
    /// Date (YYYY-MM-DD) for journal entries.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub journal_date: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct PatchSchemaVersionBody {
    pub schema_version: i32,
}

#[derive(Deserialize, ToSchema)]
pub struct PatchTitleBody {
    /// Base64-encoded encrypted title; `None` clears the title.
    pub title_b64: Option<String>,
}
