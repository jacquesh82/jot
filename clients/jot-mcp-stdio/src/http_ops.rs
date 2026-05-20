//! `HttpOps` — implements `JotOps` by forwarding each call to `jot-server` over HTTP.

use anyhow::anyhow;
use async_trait::async_trait;
use mcp_core::{AuthContext, JotOps, McpError};
use reqwest::{header, Client, Response};
use uuid::Uuid;

use jot_protocol::{
    blocks::{BlockDto, CreateBlockBody, MoveBlockBody, PatchBlockBody},
    boards::{BoardResponse, CreateBoardBody, PatchBoardBody},
    journal::JournalNoteResponse,
    link::{InitLinkResponse, LinkInfoResponse, LinkStatusResponse},
    notes::{CreateNoteBody, NoteMetadata, NotesQuery, PatchNoteBody},
    shares::DekResponse,
    suggestions::SuggestionHit,
};

pub struct HttpOps {
    base: String,
    client: Client,
}

impl HttpOps {
    pub fn new(base: String, token: String) -> anyhow::Result<Self> {
        let mut headers = header::HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            header::HeaderValue::from_str(&format!("Bearer {token}"))?,
        );
        let client = Client::builder().default_headers(headers).build()?;
        Ok(Self { base, client })
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base.trim_end_matches('/'), path)
    }

    async fn map_json<T: serde::de::DeserializeOwned>(resp: Response) -> Result<T, McpError> {
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(match status.as_u16() {
                401 => McpError::Unauthorized("token rejected by jot-server"),
                404 => McpError::NotFound(body),
                422 => McpError::InvalidArgument(body),
                _ => McpError::Backend(anyhow!("{status}: {body}")),
            });
        }
        resp.json::<T>()
            .await
            .map_err(|e| McpError::Backend(e.into()))
    }

    async fn map_bytes(resp: Response) -> Result<Vec<u8>, McpError> {
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(McpError::Backend(anyhow!("{status}: {body}")));
        }
        resp.bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| McpError::Backend(e.into()))
    }

    async fn map_empty(resp: Response) -> Result<(), McpError> {
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(match status.as_u16() {
                401 => McpError::Unauthorized("token rejected by jot-server"),
                404 => McpError::NotFound(body),
                _ => McpError::Backend(anyhow!("{status}: {body}")),
            });
        }
        Ok(())
    }
}

#[async_trait]
impl JotOps for HttpOps {
    // ── Notes ────────────────────────────────────────────────────────────────

    async fn list_notes(
        &self,
        _: &AuthContext,
        q: NotesQuery,
    ) -> Result<Vec<NoteMetadata>, McpError> {
        let resp = self
            .client
            .get(self.url("/notes"))
            .query(&[("board_id", q.board_id.to_string())])
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_json(resp).await
    }

    async fn get_note(&self, _: &AuthContext, id: Uuid) -> Result<NoteMetadata, McpError> {
        let resp = self
            .client
            .get(self.url(&format!("/notes/{id}")))
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_json(resp).await
    }

    async fn create_note(
        &self,
        _: &AuthContext,
        body: CreateNoteBody,
    ) -> Result<NoteMetadata, McpError> {
        let resp = self
            .client
            .post(self.url("/notes"))
            .json(&body)
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_json(resp).await
    }

    async fn patch_note(
        &self,
        _: &AuthContext,
        id: Uuid,
        body: PatchNoteBody,
    ) -> Result<NoteMetadata, McpError> {
        let resp = self
            .client
            .patch(self.url(&format!("/notes/{id}")))
            .json(&body)
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_json(resp).await
    }

    async fn delete_note(&self, _: &AuthContext, id: Uuid) -> Result<(), McpError> {
        let resp = self
            .client
            .delete(self.url(&format!("/notes/{id}")))
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_empty(resp).await
    }

    async fn search(
        &self,
        _: &AuthContext,
        _query: String,
        _limit: usize,
    ) -> Result<Vec<SuggestionHit>, McpError> {
        Err(McpError::InvalidArgument(
            "search: free-form text search requires a /search endpoint backed by ruvector; \
             protocol change needed before this can be wired"
                .to_string(),
        ))
    }

    // ── Blocks ───────────────────────────────────────────────────────────────

    async fn list_blocks(&self, _: &AuthContext, note_id: Uuid) -> Result<Vec<BlockDto>, McpError> {
        let resp = self
            .client
            .get(self.url(&format!("/notes/{note_id}/blocks")))
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_json(resp).await
    }

    async fn create_block(
        &self,
        _: &AuthContext,
        note_id: Uuid,
        body: CreateBlockBody,
    ) -> Result<BlockDto, McpError> {
        let resp = self
            .client
            .post(self.url(&format!("/notes/{note_id}/blocks")))
            .json(&body)
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_json(resp).await
    }

    async fn patch_block(
        &self,
        _: &AuthContext,
        id: Uuid,
        body: PatchBlockBody,
    ) -> Result<BlockDto, McpError> {
        let resp = self
            .client
            .patch(self.url(&format!("/blocks/{id}")))
            .json(&body)
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_json(resp).await
    }

    async fn move_block(
        &self,
        _: &AuthContext,
        id: Uuid,
        body: MoveBlockBody,
    ) -> Result<BlockDto, McpError> {
        let resp = self
            .client
            .post(self.url(&format!("/blocks/{id}/move")))
            .json(&body)
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_json(resp).await
    }

    async fn delete_block(&self, _: &AuthContext, id: Uuid) -> Result<(), McpError> {
        let resp = self
            .client
            .delete(self.url(&format!("/blocks/{id}")))
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_empty(resp).await
    }

    // ── Boards ───────────────────────────────────────────────────────────────

    async fn list_boards(&self, _: &AuthContext) -> Result<Vec<BoardResponse>, McpError> {
        let resp = self
            .client
            .get(self.url("/boards"))
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_json(resp).await
    }

    async fn get_board(&self, _: &AuthContext, id: Uuid) -> Result<BoardResponse, McpError> {
        let resp = self
            .client
            .get(self.url(&format!("/boards/{id}")))
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_json(resp).await
    }

    async fn create_board(
        &self,
        _: &AuthContext,
        body: CreateBoardBody,
    ) -> Result<BoardResponse, McpError> {
        let resp = self
            .client
            .post(self.url("/boards"))
            .json(&body)
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_json(resp).await
    }

    async fn patch_board(
        &self,
        _: &AuthContext,
        id: Uuid,
        body: PatchBoardBody,
    ) -> Result<BoardResponse, McpError> {
        let resp = self
            .client
            .patch(self.url(&format!("/boards/{id}")))
            .json(&body)
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_json(resp).await
    }

    async fn delete_board(&self, _: &AuthContext, id: Uuid) -> Result<(), McpError> {
        let resp = self
            .client
            .delete(self.url(&format!("/boards/{id}")))
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_empty(resp).await
    }

    // ── Journal ──────────────────────────────────────────────────────────────

    async fn open_today_journal(&self, _: &AuthContext) -> Result<JournalNoteResponse, McpError> {
        let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
        let body = jot_protocol::journal::OpenJournalBody { date: today };
        let resp = self
            .client
            .post(self.url("/journal"))
            .json(&body)
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_json(resp).await
    }

    async fn list_journal(
        &self,
        _: &AuthContext,
        since: chrono::DateTime<chrono::Utc>,
    ) -> Result<Vec<JournalNoteResponse>, McpError> {
        let resp = self
            .client
            .get(self.url("/journal"))
            .query(&[("since", since.to_rfc3339())])
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_json(resp).await
    }

    // ── Audio (blob storage) ──────────────────────────────────────────────────

    async fn download_blob(&self, _: &AuthContext, note_id: Uuid) -> Result<Vec<u8>, McpError> {
        let resp = self
            .client
            .get(self.url(&format!("/notes/{note_id}/blob")))
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_bytes(resp).await
    }

    async fn upload_blob(
        &self,
        _: &AuthContext,
        note_id: Uuid,
        bytes: Vec<u8>,
    ) -> Result<(), McpError> {
        let resp = self
            .client
            .put(self.url(&format!("/notes/{note_id}/blob")))
            .body(bytes)
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_empty(resp).await
    }

    // ── Linking ───────────────────────────────────────────────────────────────

    async fn link_init(&self, _: &AuthContext) -> Result<InitLinkResponse, McpError> {
        let resp = self
            .client
            .post(self.url("/link/init"))
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_json(resp).await
    }

    /// Poll link status by 4-digit PIN code via `GET /link/by-code/{code}`.
    async fn link_status(
        &self,
        _: &AuthContext,
        code: String,
    ) -> Result<LinkStatusResponse, McpError> {
        let resp = self
            .client
            .get(self.url(&format!("/link/by-code/{code}")))
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        // /link/by-code returns a superset; parse into LinkStatusResponse.
        Self::map_json(resp).await
    }

    /// Get full link info by PIN code via `GET /link/by-code/{code}`.
    async fn link_info(&self, _: &AuthContext, code: String) -> Result<LinkInfoResponse, McpError> {
        let resp = self
            .client
            .get(self.url(&format!("/link/by-code/{code}")))
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        // /link/by-code returns a superset of LinkInfoResponse fields.
        Self::map_json(resp).await
    }

    // ── Shares ────────────────────────────────────────────────────────────────

    async fn get_dek(&self, _: &AuthContext, note_id: Uuid) -> Result<DekResponse, McpError> {
        let resp = self
            .client
            .get(self.url(&format!("/notes/{note_id}/dek")))
            .send()
            .await
            .map_err(|e| McpError::Backend(e.into()))?;
        Self::map_json(resp).await
    }
}
