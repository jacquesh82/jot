//! `StorageOps` — production implementation of [`JotOps`] backed by
//! `server/storage`. Each method mirrors the logic of the corresponding
//! `server/api` route handler, calling the same storage functions.

use anyhow::anyhow;
use async_trait::async_trait;
use base64::Engine;
use chrono::{DateTime, Utc};
use jot_core::models::{Block, BlockType, Board, LinkSession, LinkStatus, Note, NoteType};
use jot_protocol::{
    blocks::{BlockDto, CreateBlockBody, MoveBlockBody, PatchBlockBody},
    boards::{BoardResponse, CreateBoardBody, PatchBoardBody},
    journal::JournalNoteResponse,
    link::{InitLinkResponse, LinkInfoResponse, LinkStatusResponse},
    notes::{CreateNoteBody, NoteMetadata, NotesQuery, PatchNoteBody},
    shares::DekResponse,
    suggestions::SuggestionHit,
};
use mcp_core::{AuthContext, JotOps, McpError};
use rand::Rng;
use std::sync::Arc;
use storage::{BlobStore, Db};
use uuid::Uuid;

pub struct StorageOps {
    pub db: Arc<Db>,
    pub blobs: Arc<dyn BlobStore>,
}

fn mcp_err(e: impl std::fmt::Display) -> McpError {
    McpError::Backend(anyhow!("{e}"))
}

fn note_to_metadata(note: &Note) -> NoteMetadata {
    let snippet = if note.content.is_empty() {
        None
    } else {
        String::from_utf8(note.content.clone()).ok()
    };
    NoteMetadata {
        id: note.id.to_string(),
        note_type: match note.note_type {
            NoteType::Text => "text",
            NoteType::Voice => "voice",
            NoteType::Image => "image",
        }
        .to_string(),
        color: note.color.clone(),
        board_id: note.board_id.to_string(),
        position: note.position,
        blob_key: note.blob_key.clone(),
        size: note.size,
        created_at: note.created_at.to_rfc3339(),
        updated_at: note.updated_at.to_rfc3339(),
        shared: false,
        snippet,
        encrypted: true, // owner always encrypted
        schema_version: note.schema_version,
        title_b64: note
            .title
            .as_ref()
            .map(|t| base64::engine::general_purpose::STANDARD.encode(t)),
        is_journal: note.is_journal,
        journal_date: note.journal_date.clone(),
    }
}

fn board_to_response(b: &Board) -> BoardResponse {
    BoardResponse {
        id: b.id.to_string(),
        identity_id: b.identity_id.to_string(),
        name: b.name.clone(),
        position: b.position,
        created_at: b.created_at.to_rfc3339(),
    }
}

fn block_to_dto(b: &Block) -> BlockDto {
    BlockDto {
        id: b.id.to_string(),
        note_id: b.note_id.to_string(),
        parent_block_id: b.parent_block_id.map(|p| p.to_string()),
        position: b.position,
        block_type: b.block_type.as_str().to_string(),
        content: base64::engine::general_purpose::STANDARD.encode(&b.content),
        metadata: b
            .metadata
            .as_ref()
            .map(|m| base64::engine::general_purpose::STANDARD.encode(m)),
        collapsed: b.collapsed,
        created_at: b.created_at.to_rfc3339(),
        updated_at: b.updated_at.to_rfc3339(),
    }
}

fn parse_note_type(s: &str) -> NoteType {
    match s {
        "voice" => NoteType::Voice,
        "image" => NoteType::Image,
        _ => NoteType::Text,
    }
}

#[async_trait]
impl JotOps for StorageOps {
    // ── Notes ────────────────────────────────────────────────────────────────

    async fn list_notes(
        &self,
        _ctx: &AuthContext,
        q: NotesQuery,
    ) -> Result<Vec<NoteMetadata>, McpError> {
        let notes = self.db.list_notes(q.board_id).await.map_err(mcp_err)?;
        Ok(notes.iter().map(note_to_metadata).collect())
    }

    async fn get_note(&self, _ctx: &AuthContext, id: Uuid) -> Result<NoteMetadata, McpError> {
        let note = self
            .db
            .get_note(id)
            .await
            .map_err(mcp_err)?
            .ok_or_else(|| McpError::Backend(anyhow!("note not found")))?;
        Ok(note_to_metadata(&note))
    }

    async fn create_note(
        &self,
        _ctx: &AuthContext,
        body: CreateNoteBody,
    ) -> Result<NoteMetadata, McpError> {
        let now = Utc::now();
        let note = Note {
            id: Uuid::new_v4(),
            note_type: parse_note_type(&body.note_type),
            content: body.snippet.map(|s| s.into_bytes()).unwrap_or_default(),
            thumbnail: None,
            duration_ms: None,
            color: body.color.unwrap_or_else(|| "#FFFFFF".to_string()),
            board_id: body.board_id,
            position: body.position.unwrap_or(0),
            blob_key: body.blob_key,
            size: body.size,
            created_at: now,
            updated_at: now,
            title: None,
            is_journal: false,
            journal_date: None,
            schema_version: 0,
        };
        self.db.insert_note(&note).await.map_err(mcp_err)?;
        Ok(note_to_metadata(&note))
    }

    async fn patch_note(
        &self,
        _ctx: &AuthContext,
        id: Uuid,
        body: PatchNoteBody,
    ) -> Result<NoteMetadata, McpError> {
        if let Some(pos) = body.position {
            self.db
                .update_note_position(id, pos)
                .await
                .map_err(mcp_err)?;
        }
        if let Some(color) = &body.color {
            self.db
                .update_note_color(id, color)
                .await
                .map_err(mcp_err)?;
        }
        if let Some(snippet) = &body.snippet {
            self.db
                .update_note_snippet(id, snippet.as_bytes())
                .await
                .map_err(mcp_err)?;
        }
        let note = self
            .db
            .get_note(id)
            .await
            .map_err(mcp_err)?
            .ok_or_else(|| McpError::Backend(anyhow!("note not found")))?;
        Ok(note_to_metadata(&note))
    }

    async fn delete_note(&self, _ctx: &AuthContext, id: Uuid) -> Result<(), McpError> {
        if let Some(note) = self.db.get_note(id).await.map_err(mcp_err)? {
            let _ = self.blobs.delete(&note.blob_key).await;
        }
        self.db.delete_note(id).await.map_err(mcp_err)
    }

    async fn search(
        &self,
        _ctx: &AuthContext,
        _query: String,
        _limit: usize,
    ) -> Result<Vec<SuggestionHit>, McpError> {
        Err(McpError::InvalidArgument(
            "search: free-form text search requires a /search endpoint backed by ruvector; \
             add Arc<RuVector> to StorageOps and a GET /search?q= route to wire this"
                .to_string(),
        ))
    }

    // ── Blocks ───────────────────────────────────────────────────────────────

    async fn list_blocks(
        &self,
        _ctx: &AuthContext,
        note_id: Uuid,
    ) -> Result<Vec<BlockDto>, McpError> {
        let blocks = self
            .db
            .list_blocks_for_note(note_id)
            .await
            .map_err(mcp_err)?;
        Ok(blocks.iter().map(block_to_dto).collect())
    }

    async fn create_block(
        &self,
        _ctx: &AuthContext,
        note_id: Uuid,
        body: CreateBlockBody,
    ) -> Result<BlockDto, McpError> {
        let now = Utc::now();
        let content = base64::engine::general_purpose::STANDARD
            .decode(&body.content_b64)
            .unwrap_or_default();
        let metadata = body
            .metadata_b64
            .as_ref()
            .and_then(|m| base64::engine::general_purpose::STANDARD.decode(m).ok());
        let block = Block {
            id: Uuid::new_v4(),
            note_id,
            parent_block_id: body.parent_id,
            position: body.position.unwrap_or(0.0),
            block_type: BlockType::from_str(&body.block_type),
            content,
            metadata,
            collapsed: false,
            created_at: now,
            updated_at: now,
        };
        self.db.insert_block(&block).await.map_err(mcp_err)?;
        Ok(block_to_dto(&block))
    }

    async fn patch_block(
        &self,
        _ctx: &AuthContext,
        id: Uuid,
        body: PatchBlockBody,
    ) -> Result<BlockDto, McpError> {
        let block = self
            .db
            .get_block(id)
            .await
            .map_err(mcp_err)?
            .ok_or_else(|| McpError::Backend(anyhow!("block not found")))?;
        let content = body
            .content_b64
            .as_ref()
            .and_then(|c| base64::engine::general_purpose::STANDARD.decode(c).ok())
            .unwrap_or(block.content.clone());
        let metadata = body
            .metadata_b64
            .as_ref()
            .and_then(|m| base64::engine::general_purpose::STANDARD.decode(m).ok())
            .or(block.metadata.clone());
        let block_type = body
            .block_type
            .as_deref()
            .map(BlockType::from_str)
            .unwrap_or(block.block_type);
        self.db
            .update_block_content(id, &content, metadata.as_deref(), block_type)
            .await
            .map_err(mcp_err)?;
        if let Some(collapsed) = body.collapsed {
            self.db
                .set_block_collapsed(id, collapsed)
                .await
                .map_err(mcp_err)?;
        }
        let updated = self
            .db
            .get_block(id)
            .await
            .map_err(mcp_err)?
            .ok_or_else(|| McpError::Backend(anyhow!("block not found")))?;
        Ok(block_to_dto(&updated))
    }

    async fn move_block(
        &self,
        _ctx: &AuthContext,
        id: Uuid,
        body: MoveBlockBody,
    ) -> Result<BlockDto, McpError> {
        self.db
            .move_block(id, body.new_parent_id, body.new_position)
            .await
            .map_err(mcp_err)?;
        let block = self
            .db
            .get_block(id)
            .await
            .map_err(mcp_err)?
            .ok_or_else(|| McpError::Backend(anyhow!("block not found")))?;
        Ok(block_to_dto(&block))
    }

    async fn delete_block(&self, _ctx: &AuthContext, id: Uuid) -> Result<(), McpError> {
        self.db.delete_block(id).await.map_err(mcp_err)
    }

    // ── Boards ───────────────────────────────────────────────────────────────

    async fn list_boards(&self, ctx: &AuthContext) -> Result<Vec<BoardResponse>, McpError> {
        let boards = self
            .db
            .list_boards(ctx.identity_id)
            .await
            .map_err(mcp_err)?;
        Ok(boards.iter().map(board_to_response).collect())
    }

    async fn get_board(&self, _ctx: &AuthContext, id: Uuid) -> Result<BoardResponse, McpError> {
        let board = self
            .db
            .get_board(id)
            .await
            .map_err(mcp_err)?
            .ok_or_else(|| McpError::Backend(anyhow!("board not found")))?;
        Ok(board_to_response(&board))
    }

    async fn create_board(
        &self,
        ctx: &AuthContext,
        body: CreateBoardBody,
    ) -> Result<BoardResponse, McpError> {
        let board = Board {
            id: Uuid::new_v4(),
            identity_id: ctx.identity_id,
            name: body.name,
            position: body.position.unwrap_or(0),
            created_at: Utc::now(),
        };
        self.db.insert_board(&board).await.map_err(mcp_err)?;
        Ok(board_to_response(&board))
    }

    async fn patch_board(
        &self,
        _ctx: &AuthContext,
        id: Uuid,
        body: PatchBoardBody,
    ) -> Result<BoardResponse, McpError> {
        if let Some(name) = &body.name {
            self.db.update_board_name(id, name).await.map_err(mcp_err)?;
        }
        if let Some(pos) = body.position {
            self.db
                .update_board_position(id, pos)
                .await
                .map_err(mcp_err)?;
        }
        let board = self
            .db
            .get_board(id)
            .await
            .map_err(mcp_err)?
            .ok_or_else(|| McpError::Backend(anyhow!("board not found")))?;
        Ok(board_to_response(&board))
    }

    async fn delete_board(&self, _ctx: &AuthContext, id: Uuid) -> Result<(), McpError> {
        self.db.delete_board(id).await.map_err(mcp_err)
    }

    // ── Journal ──────────────────────────────────────────────────────────────

    async fn open_today_journal(&self, ctx: &AuthContext) -> Result<JournalNoteResponse, McpError> {
        let today = Utc::now().format("%Y-%m-%d").to_string();
        if let Some(existing) = self
            .db
            .find_journal_note(ctx.identity_id, &today)
            .await
            .map_err(mcp_err)?
        {
            return Ok(JournalNoteResponse {
                note_id: existing.id.to_string(),
                board_id: existing.board_id.to_string(),
                journal_date: today,
                created: false,
            });
        }
        let board = self
            .db
            .find_or_create_journal_board(ctx.identity_id)
            .await
            .map_err(mcp_err)?;
        let now = Utc::now();
        let note = Note {
            id: Uuid::new_v4(),
            note_type: NoteType::Text,
            content: Vec::new(),
            thumbnail: None,
            duration_ms: None,
            color: "#FFFFFF".into(),
            board_id: board.id,
            position: 0,
            blob_key: Uuid::new_v4().to_string(),
            size: 0,
            created_at: now,
            updated_at: now,
            title: None,
            is_journal: true,
            journal_date: Some(today.clone()),
            schema_version: 1,
        };
        self.db.insert_note(&note).await.map_err(mcp_err)?;
        Ok(JournalNoteResponse {
            note_id: note.id.to_string(),
            board_id: board.id.to_string(),
            journal_date: today,
            created: true,
        })
    }

    async fn list_journal(
        &self,
        ctx: &AuthContext,
        since: DateTime<Utc>,
    ) -> Result<Vec<JournalNoteResponse>, McpError> {
        let notes = self
            .db
            .list_journal_notes(ctx.identity_id, since)
            .await
            .map_err(mcp_err)?;
        Ok(notes
            .into_iter()
            .map(|n| JournalNoteResponse {
                note_id: n.id.to_string(),
                board_id: n.board_id.to_string(),
                journal_date: n.journal_date.unwrap_or_default(),
                created: false,
            })
            .collect())
    }

    // ── Audio (blob storage) ─────────────────────────────────────────────────

    async fn download_blob(&self, _ctx: &AuthContext, note_id: Uuid) -> Result<Vec<u8>, McpError> {
        let note = self
            .db
            .get_note(note_id)
            .await
            .map_err(mcp_err)?
            .ok_or_else(|| McpError::Backend(anyhow!("note not found")))?;
        self.blobs.get(&note.blob_key).await.map_err(mcp_err)
    }

    async fn upload_blob(
        &self,
        _ctx: &AuthContext,
        note_id: Uuid,
        bytes: Vec<u8>,
    ) -> Result<(), McpError> {
        let note = self
            .db
            .get_note(note_id)
            .await
            .map_err(mcp_err)?
            .ok_or_else(|| McpError::Backend(anyhow!("note not found")))?;
        self.blobs
            .put(&note.blob_key, &bytes)
            .await
            .map_err(mcp_err)
    }

    // ── Linking ──────────────────────────────────────────────────────────────

    async fn link_init(&self, _ctx: &AuthContext) -> Result<InitLinkResponse, McpError> {
        let token = Uuid::new_v4().to_string();
        let code = format!("{:04}", rand::thread_rng().gen_range(0..10000));
        let expires_at = Utc::now() + chrono::Duration::minutes(5);
        let session = LinkSession {
            token: token.clone(),
            code: code.clone(),
            status: LinkStatus::Pending,
            pub_key_initiator: String::new(),
            encrypted_symkey: None,
            expires_at,
        };
        self.db.insert_link(&session).await.map_err(mcp_err)?;
        Ok(InitLinkResponse {
            token,
            code,
            expires_at: expires_at.to_rfc3339(),
        })
    }

    async fn link_status(
        &self,
        _ctx: &AuthContext,
        code: String,
    ) -> Result<LinkStatusResponse, McpError> {
        let session = self
            .db
            .get_link_by_code(&code)
            .await
            .map_err(mcp_err)?
            .ok_or_else(|| McpError::Backend(anyhow!("link session not found")))?;
        let status = match session.status {
            LinkStatus::Pending => "pending",
            LinkStatus::Confirmed => "confirmed",
            LinkStatus::Expired => "expired",
        };
        let jwt = if session.status == LinkStatus::Confirmed {
            session
                .encrypted_symkey
                .and_then(|b| String::from_utf8(b).ok())
        } else {
            None
        };
        Ok(LinkStatusResponse {
            status: status.to_string(),
            jwt,
        })
    }

    async fn link_info(
        &self,
        _ctx: &AuthContext,
        code: String,
    ) -> Result<LinkInfoResponse, McpError> {
        let session = self
            .db
            .get_link_by_code(&code)
            .await
            .map_err(mcp_err)?
            .ok_or_else(|| McpError::Backend(anyhow!("link session not found")))?;
        let status = match session.status {
            LinkStatus::Pending => "pending",
            LinkStatus::Confirmed => "confirmed",
            LinkStatus::Expired => "expired",
        };
        Ok(LinkInfoResponse {
            token: session.token,
            code: session.code,
            status: status.to_string(),
            expires_at: session.expires_at.to_rfc3339(),
        })
    }

    // ── Shares ───────────────────────────────────────────────────────────────

    async fn get_dek(&self, ctx: &AuthContext, note_id: Uuid) -> Result<DekResponse, McpError> {
        let id_str = note_id.to_string();
        let identity_str = ctx.identity_id.to_string();
        let dek = self
            .db
            .get_note_dek(&id_str, &identity_str)
            .await
            .map_err(mcp_err)?
            .ok_or_else(|| McpError::Backend(anyhow!("DEK not found")))?;

        let note = self
            .db
            .get_note(note_id)
            .await
            .map_err(mcp_err)?
            .ok_or_else(|| McpError::Backend(anyhow!("note not found")))?;
        let board = self
            .db
            .get_board(note.board_id)
            .await
            .map_err(mcp_err)?
            .ok_or_else(|| McpError::Backend(anyhow!("board not found")))?;
        let owner_id = board.identity_id.to_string();
        let owner_pubkey = if owner_id != identity_str {
            self.db
                .get_identity_by_id(&owner_id)
                .await
                .map_err(mcp_err)?
                .and_then(|i| i.public_key_x25519)
                .map(hex::encode)
        } else {
            None
        };

        Ok(DekResponse {
            encrypted_dek: hex::encode(dek),
            owner_pubkey_x25519: owner_pubkey,
        })
    }
}
