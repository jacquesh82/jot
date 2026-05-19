use crate::auth::AuthContext;
use crate::error::McpError;
use async_trait::async_trait;
use jot_protocol::{
    blocks::{BlockDto, CreateBlockBody, MoveBlockBody, PatchBlockBody},
    boards::{BoardResponse, CreateBoardBody, PatchBoardBody},
    journal::JournalNoteResponse,
    link::{InitLinkResponse, LinkInfoResponse, LinkStatusResponse},
    notes::{CreateNoteBody, NoteMetadata, NotesQuery, PatchNoteBody},
    shares::DekResponse,
    suggestions::SuggestionHit,
};
use uuid::Uuid;

#[async_trait]
pub trait JotOps: Send + Sync + 'static {
    // ── Notes ────────────────────────────────────────────────────────
    async fn list_notes(
        &self,
        ctx: &AuthContext,
        q: NotesQuery,
    ) -> Result<Vec<NoteMetadata>, McpError>;
    async fn get_note(&self, ctx: &AuthContext, id: Uuid) -> Result<NoteMetadata, McpError>;
    async fn create_note(
        &self,
        ctx: &AuthContext,
        body: CreateNoteBody,
    ) -> Result<NoteMetadata, McpError>;
    async fn patch_note(
        &self,
        ctx: &AuthContext,
        id: Uuid,
        body: PatchNoteBody,
    ) -> Result<NoteMetadata, McpError>;
    async fn delete_note(&self, ctx: &AuthContext, id: Uuid) -> Result<(), McpError>;
    async fn search(
        &self,
        ctx: &AuthContext,
        query: String,
        limit: usize,
    ) -> Result<Vec<SuggestionHit>, McpError>;

    // ── Blocks ───────────────────────────────────────────────────────
    async fn list_blocks(
        &self,
        ctx: &AuthContext,
        note_id: Uuid,
    ) -> Result<Vec<BlockDto>, McpError>;
    async fn create_block(
        &self,
        ctx: &AuthContext,
        note_id: Uuid,
        body: CreateBlockBody,
    ) -> Result<BlockDto, McpError>;
    async fn patch_block(
        &self,
        ctx: &AuthContext,
        id: Uuid,
        body: PatchBlockBody,
    ) -> Result<BlockDto, McpError>;
    async fn move_block(
        &self,
        ctx: &AuthContext,
        id: Uuid,
        body: MoveBlockBody,
    ) -> Result<BlockDto, McpError>;
    async fn delete_block(&self, ctx: &AuthContext, id: Uuid) -> Result<(), McpError>;

    // ── Boards ───────────────────────────────────────────────────────
    async fn list_boards(&self, ctx: &AuthContext) -> Result<Vec<BoardResponse>, McpError>;
    async fn get_board(&self, ctx: &AuthContext, id: Uuid) -> Result<BoardResponse, McpError>;
    async fn create_board(
        &self,
        ctx: &AuthContext,
        body: CreateBoardBody,
    ) -> Result<BoardResponse, McpError>;
    async fn patch_board(
        &self,
        ctx: &AuthContext,
        id: Uuid,
        body: PatchBoardBody,
    ) -> Result<BoardResponse, McpError>;
    async fn delete_board(&self, ctx: &AuthContext, id: Uuid) -> Result<(), McpError>;

    // ── Journal ──────────────────────────────────────────────────────
    async fn open_today_journal(&self, ctx: &AuthContext) -> Result<JournalNoteResponse, McpError>;
    async fn list_journal(
        &self,
        ctx: &AuthContext,
        since: chrono::DateTime<chrono::Utc>,
    ) -> Result<Vec<JournalNoteResponse>, McpError>;

    // ── Audio (blob storage) ────────────────────────────────────────
    async fn download_blob(&self, ctx: &AuthContext, note_id: Uuid) -> Result<Vec<u8>, McpError>;
    async fn upload_blob(
        &self,
        ctx: &AuthContext,
        note_id: Uuid,
        bytes: Vec<u8>,
    ) -> Result<(), McpError>;

    // ── Linking ──────────────────────────────────────────────────────
    async fn link_init(&self, ctx: &AuthContext) -> Result<InitLinkResponse, McpError>;
    async fn link_status(
        &self,
        ctx: &AuthContext,
        code: String,
    ) -> Result<LinkStatusResponse, McpError>;
    async fn link_info(
        &self,
        ctx: &AuthContext,
        code: String,
    ) -> Result<LinkInfoResponse, McpError>;

    // ── Shares ───────────────────────────────────────────────────────
    async fn get_dek(&self, ctx: &AuthContext, note_id: Uuid) -> Result<DekResponse, McpError>;
}
