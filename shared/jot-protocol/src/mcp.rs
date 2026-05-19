//! MCP tool argument and result types. These are the JSON-Schema shapes
//! presented to LLMs via the MCP protocol.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SearchArgs {
    /// The search query string.
    pub query: String,
    /// Maximum number of results to return. Defaults to 20.
    #[serde(default = "default_limit")]
    pub limit: usize,
}

fn default_limit() -> usize {
    20
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GetNoteArgs {
    /// The UUID of the note to retrieve.
    pub id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DeleteNoteArgs {
    /// The UUID of the note to delete.
    pub id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GetBoardArgs {
    /// The UUID of the board to retrieve.
    pub id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DeleteBoardArgs {
    /// The UUID of the board to delete.
    pub id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AppendBlockArgs {
    /// The UUID of the note to append a block to.
    pub note_id: Uuid,
    /// Base64-encoded block content.
    pub content_b64: String,
    /// Block type, e.g. "text", "heading", "code".
    pub block_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct MoveToBoardArgs {
    /// The UUID of the note to move.
    pub note_id: Uuid,
    /// The UUID of the destination board.
    pub board_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ListBlocksArgs {
    /// The UUID of the note whose blocks to list.
    pub note_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PatchBlockArgs {
    /// The UUID of the block to patch.
    pub id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DeleteBlockArgs {
    /// The UUID of the block to delete.
    pub id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct MoveBlockArgs {
    /// The UUID of the block to move.
    pub id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ListJournalArgs {
    /// ISO-8601 timestamp; only entries since this date are returned.
    pub since: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct DownloadAudioArgs {
    /// UUID of the note whose audio blob to download.
    pub note_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct UploadAudioArgs {
    /// UUID of the note to attach the audio blob to.
    pub note_id: Uuid,
    /// Base64-encoded audio bytes.
    pub bytes_b64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct LinkStatusArgs {
    /// The 4-digit PIN code from the linking flow.
    pub code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct LinkInfoArgs {
    /// The 4-digit PIN code from the linking flow.
    pub code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct GetDekArgs {
    /// UUID of the note whose DEK to retrieve.
    pub note_id: Uuid,
}
