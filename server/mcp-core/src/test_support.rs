use crate::{auth::AuthContext, error::McpError, ops::JotOps};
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
use std::collections::BTreeSet;
use uuid::Uuid;

pub fn fake_ctx(scopes: &[&str]) -> AuthContext {
    AuthContext {
        identity_id: Uuid::new_v4(),
        device_id: Uuid::new_v4(),
        scopes: scopes
            .iter()
            .map(|s| s.to_string())
            .collect::<BTreeSet<_>>(),
    }
}

#[derive(Default)]
pub struct FakeOps;

#[async_trait]
impl JotOps for FakeOps {
    async fn list_notes(
        &self,
        _: &AuthContext,
        _: NotesQuery,
    ) -> Result<Vec<NoteMetadata>, McpError> {
        Ok(vec![])
    }
    async fn get_note(&self, _: &AuthContext, _: Uuid) -> Result<NoteMetadata, McpError> {
        Err(McpError::NotFound("note".into()))
    }
    async fn create_note(
        &self,
        _: &AuthContext,
        _: CreateNoteBody,
    ) -> Result<NoteMetadata, McpError> {
        Ok(NoteMetadata::default())
    }
    async fn patch_note(
        &self,
        _: &AuthContext,
        _: Uuid,
        _: PatchNoteBody,
    ) -> Result<NoteMetadata, McpError> {
        Ok(NoteMetadata::default())
    }
    async fn delete_note(&self, _: &AuthContext, _: Uuid) -> Result<(), McpError> {
        Ok(())
    }
    async fn search(
        &self,
        _: &AuthContext,
        _: String,
        _: usize,
    ) -> Result<Vec<SuggestionHit>, McpError> {
        Ok(vec![])
    }

    async fn list_blocks(&self, _: &AuthContext, _: Uuid) -> Result<Vec<BlockDto>, McpError> {
        Ok(vec![])
    }
    async fn create_block(
        &self,
        _: &AuthContext,
        _: Uuid,
        _: CreateBlockBody,
    ) -> Result<BlockDto, McpError> {
        Ok(BlockDto::default())
    }
    async fn patch_block(
        &self,
        _: &AuthContext,
        _: Uuid,
        _: PatchBlockBody,
    ) -> Result<BlockDto, McpError> {
        Ok(BlockDto::default())
    }
    async fn move_block(
        &self,
        _: &AuthContext,
        _: Uuid,
        _: MoveBlockBody,
    ) -> Result<BlockDto, McpError> {
        Ok(BlockDto::default())
    }
    async fn delete_block(&self, _: &AuthContext, _: Uuid) -> Result<(), McpError> {
        Ok(())
    }

    async fn list_boards(&self, _: &AuthContext) -> Result<Vec<BoardResponse>, McpError> {
        Ok(vec![])
    }
    async fn get_board(&self, _: &AuthContext, _: Uuid) -> Result<BoardResponse, McpError> {
        Err(McpError::NotFound("board".into()))
    }
    async fn create_board(
        &self,
        _: &AuthContext,
        _: CreateBoardBody,
    ) -> Result<BoardResponse, McpError> {
        Ok(BoardResponse::default())
    }
    async fn patch_board(
        &self,
        _: &AuthContext,
        _: Uuid,
        _: PatchBoardBody,
    ) -> Result<BoardResponse, McpError> {
        Ok(BoardResponse::default())
    }
    async fn delete_board(&self, _: &AuthContext, _: Uuid) -> Result<(), McpError> {
        Ok(())
    }

    async fn open_today_journal(&self, _: &AuthContext) -> Result<JournalNoteResponse, McpError> {
        Ok(JournalNoteResponse::default())
    }
    async fn list_journal(
        &self,
        _: &AuthContext,
        _: chrono::DateTime<chrono::Utc>,
    ) -> Result<Vec<JournalNoteResponse>, McpError> {
        Ok(vec![])
    }

    async fn download_blob(&self, _: &AuthContext, _: Uuid) -> Result<Vec<u8>, McpError> {
        Ok(vec![])
    }
    async fn upload_blob(&self, _: &AuthContext, _: Uuid, _: Vec<u8>) -> Result<(), McpError> {
        Ok(())
    }

    async fn link_init(&self, _: &AuthContext) -> Result<InitLinkResponse, McpError> {
        Ok(InitLinkResponse::default())
    }
    async fn link_status(
        &self,
        _: &AuthContext,
        _: String,
    ) -> Result<LinkStatusResponse, McpError> {
        Ok(LinkStatusResponse::default())
    }
    async fn link_info(&self, _: &AuthContext, _: String) -> Result<LinkInfoResponse, McpError> {
        Ok(LinkInfoResponse::default())
    }

    async fn get_dek(&self, _: &AuthContext, _: Uuid) -> Result<DekResponse, McpError> {
        Ok(DekResponse::default())
    }
}
