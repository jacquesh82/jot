use crate::auth::middleware::AuthenticatedDevice;
use crate::state::{AppState, WsEvent};
use crate::ApiError;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use base64::Engine;
use chrono::Utc;
use jot_core::models::{Block, BlockType};
use serde::{Deserialize, Serialize};
use storage::db::shares::permission_allows;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Serialize, ToSchema)]
pub struct BlockDto {
    pub id: String,
    pub note_id: String,
    pub parent_block_id: Option<String>,
    pub position: f64,
    pub block_type: String,
    /// Base64-encoded content bytes.
    pub content: String,
    /// Base64-encoded metadata bytes, if any.
    pub metadata: Option<String>,
    pub collapsed: bool,
    pub created_at: String,
    pub updated_at: String,
}

fn to_dto(b: &Block) -> BlockDto {
    let b64 = base64::engine::general_purpose::STANDARD;
    BlockDto {
        id: b.id.to_string(),
        note_id: b.note_id.to_string(),
        parent_block_id: b.parent_block_id.map(|p| p.to_string()),
        position: b.position,
        block_type: b.block_type.as_str().to_string(),
        content: b64.encode(&b.content),
        metadata: b.metadata.as_ref().map(|m| b64.encode(m)),
        collapsed: b.collapsed,
        created_at: b.created_at.to_rfc3339(),
        updated_at: b.updated_at.to_rfc3339(),
    }
}

#[derive(Deserialize, ToSchema)]
pub struct CreateBlockBody {
    pub parent_id: Option<Uuid>,
    pub position: Option<f64>,
    pub block_type: String,
    pub content_b64: String,
    pub metadata_b64: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct PatchBlockBody {
    pub block_type: Option<String>,
    pub content_b64: Option<String>,
    pub metadata_b64: Option<String>,
    pub collapsed: Option<bool>,
}

#[derive(Deserialize, ToSchema)]
pub struct MoveBlockBody {
    pub new_parent_id: Option<Uuid>,
    pub new_position: f64,
}

fn decode_b64(s: &str) -> Result<Vec<u8>, ApiError> {
    base64::engine::general_purpose::STANDARD
        .decode(s)
        .map_err(|_| ApiError::BadRequest("invalid base64".into()))
}

async fn require_write(state: &AppState, note_id: Uuid, identity: &str) -> Result<(), ApiError> {
    let perm = state
        .db
        .note_permission_for(&note_id.to_string(), identity)
        .await?;
    if !permission_allows(&perm, "write") {
        return Err(ApiError::Forbidden("no write permission on note".into()));
    }
    Ok(())
}

/// Effective permission of `identity` on a specific block.
///
/// Order of precedence:
/// 1. The note owner (`delete` on the note) keeps full access regardless.
/// 2. If the block has any explicit overrides, those REPLACE the note-level
///    permission (a non-listed identity gets `"none"`).
/// 3. Otherwise the note-level permission applies.
async fn effective_block_permission(
    state: &AppState,
    block: &Block,
    identity: &str,
) -> Result<String, ApiError> {
    let note_perm = state
        .db
        .note_permission_for(block.note_id.to_string().as_str(), identity)
        .await?;
    if note_perm == "delete" {
        // Owner — full access regardless of overrides.
        return Ok(note_perm);
    }
    if state.db.has_any_block_permissions(block.id).await? {
        return Ok(state
            .db
            .block_permission_for(block.id, identity)
            .await?
            .unwrap_or_else(|| "none".into()));
    }
    Ok(note_perm)
}

async fn require_block_perm(
    state: &AppState,
    block: &Block,
    identity: &str,
    required: &str,
) -> Result<(), ApiError> {
    let perm = effective_block_permission(state, block, identity).await?;
    if !permission_allows(&perm, required) {
        return Err(ApiError::Forbidden(format!(
            "no {} permission on block",
            required
        )));
    }
    Ok(())
}

pub async fn list_blocks(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path(note_id): Path<Uuid>,
) -> Result<Json<Vec<BlockDto>>, ApiError> {
    let perm = state
        .db
        .note_permission_for(&note_id.to_string(), &auth.0.identity_id)
        .await?;
    if !permission_allows(&perm, "read") {
        return Err(ApiError::Forbidden("no read permission on note".into()));
    }
    let blocks = state.db.list_blocks_for_note(note_id).await?;
    // Filter out blocks where the caller lacks read via explicit overrides.
    let mut visible = Vec::with_capacity(blocks.len());
    for b in &blocks {
        let bp = effective_block_permission(&state, b, &auth.0.identity_id).await?;
        if permission_allows(&bp, "read") {
            visible.push(to_dto(b));
        }
    }
    Ok(Json(visible))
}

pub async fn create_block(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path(note_id): Path<Uuid>,
    Json(body): Json<CreateBlockBody>,
) -> Result<(StatusCode, Json<BlockDto>), ApiError> {
    require_write(&state, note_id, &auth.0.identity_id).await?;
    let now = Utc::now();
    let position = match body.position {
        Some(p) => p,
        None => state.db.max_position(note_id, body.parent_id).await? + 1.0,
    };
    let b = Block {
        id: Uuid::new_v4(),
        note_id,
        parent_block_id: body.parent_id,
        position,
        block_type: BlockType::from_str(&body.block_type),
        content: decode_b64(&body.content_b64)?,
        metadata: body.metadata_b64.as_deref().map(decode_b64).transpose()?,
        collapsed: false,
        created_at: now,
        updated_at: now,
    };
    state.db.insert_block(&b).await?;
    let _ = state.ws_tx.send(WsEvent::BlockCreated {
        note_id: note_id.to_string(),
        block_id: b.id.to_string(),
    });
    Ok((StatusCode::CREATED, Json(to_dto(&b))))
}

pub async fn get_block(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path(id): Path<Uuid>,
) -> Result<Json<BlockDto>, ApiError> {
    let b = state.db.get_block(id).await?.ok_or(ApiError::NotFound)?;
    require_block_perm(&state, &b, &auth.0.identity_id, "read").await?;
    Ok(Json(to_dto(&b)))
}

pub async fn patch_block(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path(id): Path<Uuid>,
    Json(body): Json<PatchBlockBody>,
) -> Result<Json<BlockDto>, ApiError> {
    let existing = state.db.get_block(id).await?.ok_or(ApiError::NotFound)?;
    require_block_perm(&state, &existing, &auth.0.identity_id, "write").await?;

    // Snapshot the previous content for version history (throttled to once per minute).
    if body.content_b64.is_some() {
        let now = chrono::Utc::now();
        let should_snapshot = match state.db.last_block_version_at(id).await? {
            Some(t) => (now - t).num_seconds() >= 60,
            None => true,
        };
        if should_snapshot {
            let v = storage::db::block_versions::BlockVersion {
                id: uuid::Uuid::new_v4(),
                block_id: id,
                block_type: existing.block_type,
                content: existing.content.clone(),
                metadata: existing.metadata.clone(),
                created_at: now,
            };
            let _ = state.db.insert_block_version(&v).await; // best-effort
        }
    }

    let new_type = body
        .block_type
        .as_deref()
        .map(BlockType::from_str)
        .unwrap_or(existing.block_type);
    let new_content = match body.content_b64 {
        Some(s) => decode_b64(&s)?,
        None => existing.content.clone(),
    };
    let new_meta = match body.metadata_b64 {
        Some(s) => Some(decode_b64(&s)?),
        None => existing.metadata.clone(),
    };
    state
        .db
        .update_block_content(id, &new_content, new_meta.as_deref(), new_type)
        .await?;
    if let Some(c) = body.collapsed {
        state.db.set_block_collapsed(id, c).await?;
    }
    let refreshed = state.db.get_block(id).await?.ok_or(ApiError::NotFound)?;
    let _ = state.ws_tx.send(WsEvent::BlockUpdated {
        note_id: existing.note_id.to_string(),
        block_id: id.to_string(),
    });
    Ok(Json(to_dto(&refreshed)))
}

pub async fn delete_block(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let existing = state.db.get_block(id).await?.ok_or(ApiError::NotFound)?;
    require_block_perm(&state, &existing, &auth.0.identity_id, "delete").await?;
    state.db.delete_block(id).await?;
    let _ = state.ws_tx.send(WsEvent::BlockDeleted {
        note_id: existing.note_id.to_string(),
        block_id: id.to_string(),
    });
    Ok(StatusCode::NO_CONTENT)
}

pub async fn move_block(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path(id): Path<Uuid>,
    Json(body): Json<MoveBlockBody>,
) -> Result<StatusCode, ApiError> {
    let existing = state.db.get_block(id).await?.ok_or(ApiError::NotFound)?;
    require_block_perm(&state, &existing, &auth.0.identity_id, "write").await?;
    state
        .db
        .move_block(id, body.new_parent_id, body.new_position)
        .await?;
    let _ = state.ws_tx.send(WsEvent::BlockMoved {
        note_id: existing.note_id.to_string(),
        block_id: id.to_string(),
    });
    Ok(StatusCode::NO_CONTENT)
}

pub async fn indent_block(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let b = state.db.get_block(id).await?.ok_or(ApiError::NotFound)?;
    require_block_perm(&state, &b, &auth.0.identity_id, "write").await?;
    let prev = state
        .db
        .previous_sibling(b.note_id, b.parent_block_id, b.position)
        .await?
        .ok_or_else(|| ApiError::BadRequest("no preceding sibling to indent under".into()))?;
    let max_under_prev = state.db.max_position(b.note_id, Some(prev.id)).await?;
    state
        .db
        .move_block(id, Some(prev.id), max_under_prev + 1.0)
        .await?;
    let _ = state.ws_tx.send(WsEvent::BlockMoved {
        note_id: b.note_id.to_string(),
        block_id: id.to_string(),
    });
    Ok(StatusCode::NO_CONTENT)
}

pub async fn outdent_block(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let b = state.db.get_block(id).await?.ok_or(ApiError::NotFound)?;
    require_block_perm(&state, &b, &auth.0.identity_id, "write").await?;
    let parent_id = b
        .parent_block_id
        .ok_or_else(|| ApiError::BadRequest("block is already at root".into()))?;
    let parent = state
        .db
        .get_block(parent_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    let next_pos = parent.position + 0.5;
    state
        .db
        .move_block(id, parent.parent_block_id, next_pos)
        .await?;
    let _ = state.ws_tx.send(WsEvent::BlockMoved {
        note_id: b.note_id.to_string(),
        block_id: id.to_string(),
    });
    Ok(StatusCode::NO_CONTENT)
}

pub async fn block_backlinks(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<storage::db::block_links::BackLinkRow>>, ApiError> {
    // Reader must have read on the target block itself.
    let target = state.db.get_block(id).await?.ok_or(ApiError::NotFound)?;
    require_block_perm(&state, &target, &auth.0.identity_id, "read").await?;
    let mut visible = Vec::new();
    for l in state.db.backlinks_to_block(id).await? {
        if let Some(src) = state.db.get_block(l.source_block_id).await? {
            let perm = state
                .db
                .note_permission_for(src.note_id.to_string().as_str(), &auth.0.identity_id)
                .await?;
            if permission_allows(&perm, "read") {
                visible.push(storage::db::block_links::BackLinkRow {
                    source_block_id: l.source_block_id.to_string(),
                    source_note_id: src.note_id.to_string(),
                    link_kind: l.link_kind.as_str().to_string(),
                });
            }
        }
    }
    Ok(Json(visible))
}

pub async fn note_backlinks(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<storage::db::block_links::BackLinkRow>>, ApiError> {
    let mut visible = Vec::new();
    for l in state.db.backlinks_to_note(id).await? {
        if let Some(src) = state.db.get_block(l.source_block_id).await? {
            let perm = state
                .db
                .note_permission_for(src.note_id.to_string().as_str(), &auth.0.identity_id)
                .await?;
            if permission_allows(&perm, "read") {
                visible.push(storage::db::block_links::BackLinkRow {
                    source_block_id: l.source_block_id.to_string(),
                    source_note_id: src.note_id.to_string(),
                    link_kind: l.link_kind.as_str().to_string(),
                });
            }
        }
    }
    Ok(Json(visible))
}

#[derive(Deserialize, ToSchema)]
pub struct PutLinksBody {
    pub links: Vec<LinkInput>,
}

#[derive(Deserialize, ToSchema)]
pub struct LinkInput {
    pub target_kind: String,
    pub target_id: String,
    pub link_kind: String,
}

pub async fn put_block_links(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path(id): Path<Uuid>,
    Json(body): Json<PutLinksBody>,
) -> Result<StatusCode, ApiError> {
    let b = state.db.get_block(id).await?.ok_or(ApiError::NotFound)?;
    require_block_perm(&state, &b, &auth.0.identity_id, "write").await?;
    let now = Utc::now();
    let links: Vec<_> = body
        .links
        .into_iter()
        .map(|l| jot_core::models::BlockLink {
            id: Uuid::new_v4(),
            source_block_id: id,
            target_kind: jot_core::models::TargetKind::from_str(&l.target_kind)
                .unwrap_or(jot_core::models::TargetKind::Note),
            target_id: l.target_id,
            link_kind: jot_core::models::LinkKind::from_str(&l.link_kind)
                .unwrap_or(jot_core::models::LinkKind::PageRef),
            created_at: now,
        })
        .collect();
    state.db.replace_links_for_block(id, &links).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, ToSchema)]
pub struct VersionDto {
    pub id: String,
    pub block_id: String,
    pub block_type: String,
    pub content_b64: String,
    pub metadata_b64: Option<String>,
    pub created_at: String,
}

pub async fn list_versions(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<VersionDto>>, ApiError> {
    let b = state.db.get_block(id).await?.ok_or(ApiError::NotFound)?;
    require_block_perm(&state, &b, &auth.0.identity_id, "read").await?;
    let versions = state.db.list_block_versions(id).await?;
    let b64 = base64::engine::general_purpose::STANDARD;
    Ok(Json(
        versions
            .into_iter()
            .map(|v| VersionDto {
                id: v.id.to_string(),
                block_id: v.block_id.to_string(),
                block_type: v.block_type.as_str().to_string(),
                content_b64: b64.encode(&v.content),
                metadata_b64: v.metadata.as_deref().map(|m| b64.encode(m)),
                created_at: v.created_at.to_rfc3339(),
            })
            .collect(),
    ))
}

#[derive(Serialize, ToSchema)]
pub struct BlockCommentDto {
    pub id: String,
    pub block_id: String,
    pub author_id: String,
    pub content_b64: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateCommentBody {
    pub content_b64: String,
}

fn comment_to_dto(c: &storage::db::block_comments::BlockComment) -> BlockCommentDto {
    let b64 = base64::engine::general_purpose::STANDARD;
    BlockCommentDto {
        id: c.id.to_string(),
        block_id: c.block_id.to_string(),
        author_id: c.author_id.to_string(),
        content_b64: b64.encode(&c.content),
        created_at: c.created_at.to_rfc3339(),
        updated_at: c.updated_at.to_rfc3339(),
    }
}

pub async fn list_comments(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<BlockCommentDto>>, ApiError> {
    let b = state.db.get_block(id).await?.ok_or(ApiError::NotFound)?;
    require_block_perm(&state, &b, &auth.0.identity_id, "read").await?;
    let cs = state.db.list_block_comments(id).await?;
    Ok(Json(cs.iter().map(comment_to_dto).collect()))
}

pub async fn create_comment(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path(id): Path<Uuid>,
    Json(body): Json<CreateCommentBody>,
) -> Result<(StatusCode, Json<BlockCommentDto>), ApiError> {
    let b = state.db.get_block(id).await?.ok_or(ApiError::NotFound)?;
    require_block_perm(&state, &b, &auth.0.identity_id, "write").await?;
    let author = Uuid::parse_str(&auth.0.identity_id)
        .map_err(|_| ApiError::BadRequest("bad identity".into()))?;
    let content = decode_b64(&body.content_b64)?;
    let now = Utc::now();
    let c = storage::db::block_comments::BlockComment {
        id: Uuid::new_v4(),
        block_id: id,
        author_id: author,
        content,
        created_at: now,
        updated_at: now,
    };
    state.db.insert_block_comment(&c).await?;
    Ok((StatusCode::CREATED, Json(comment_to_dto(&c))))
}

pub async fn delete_comment(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path((block_id, comment_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let b = state.db.get_block(block_id).await?.ok_or(ApiError::NotFound)?;
    let c = state
        .db
        .get_block_comment(comment_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    if c.block_id != block_id {
        return Err(ApiError::BadRequest(
            "comment does not belong to this block".into(),
        ));
    }
    let perm = effective_block_permission(&state, &b, &auth.0.identity_id).await?;
    let is_author = c.author_id.to_string() == auth.0.identity_id;
    if !is_author && !permission_allows(&perm, "delete") {
        return Err(ApiError::Forbidden(
            "only the author or someone with delete on the note can remove this".into(),
        ));
    }
    state.db.delete_block_comment(comment_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn comment_counts(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path(note_id): Path<Uuid>,
) -> Result<Json<std::collections::HashMap<String, i64>>, ApiError> {
    let perm = state
        .db
        .note_permission_for(note_id.to_string().as_str(), &auth.0.identity_id)
        .await?;
    if !permission_allows(&perm, "read") {
        return Err(ApiError::Forbidden("no read on this note".into()));
    }
    let pairs = state.db.comment_counts_for_note(note_id).await?;
    Ok(Json(
        pairs.into_iter().map(|(id, n)| (id.to_string(), n)).collect(),
    ))
}

pub async fn restore_version(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path((block_id, version_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let b = state.db.get_block(block_id).await?.ok_or(ApiError::NotFound)?;
    require_block_perm(&state, &b, &auth.0.identity_id, "write").await?;
    let v = state
        .db
        .get_block_version(version_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    if v.block_id != block_id {
        return Err(ApiError::BadRequest(
            "version does not belong to this block".into(),
        ));
    }
    // Snapshot the CURRENT content first so the restore itself is undoable via the same panel.
    let now = chrono::Utc::now();
    let _ = state
        .db
        .insert_block_version(&storage::db::block_versions::BlockVersion {
            id: uuid::Uuid::new_v4(),
            block_id,
            block_type: b.block_type,
            content: b.content.clone(),
            metadata: b.metadata.clone(),
            created_at: now,
        })
        .await;
    state
        .db
        .update_block_content(block_id, &v.content, v.metadata.as_deref(), v.block_type)
        .await?;
    let _ = state.ws_tx.send(WsEvent::BlockUpdated {
        note_id: b.note_id.to_string(),
        block_id: block_id.to_string(),
    });
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Per-block permissions
// ---------------------------------------------------------------------------

#[derive(Serialize, ToSchema)]
pub struct BlockPermissionDto {
    pub identity_id: String,
    pub permission: String,
    pub created_at: String,
}

#[derive(Deserialize, ToSchema)]
pub struct SetBlockPermissionBody {
    pub identity_id: Uuid,
    /// "read" | "write" | "delete"
    pub permission: String,
}

async fn require_note_owner(
    state: &AppState,
    block: &Block,
    identity: &str,
) -> Result<(), ApiError> {
    let note_perm = state
        .db
        .note_permission_for(block.note_id.to_string().as_str(), identity)
        .await?;
    if note_perm != "delete" {
        return Err(ApiError::Forbidden(
            "only the note owner can manage block permissions".into(),
        ));
    }
    Ok(())
}

pub async fn list_block_permissions(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<BlockPermissionDto>>, ApiError> {
    let b = state.db.get_block(id).await?.ok_or(ApiError::NotFound)?;
    require_note_owner(&state, &b, &auth.0.identity_id).await?;
    let perms = state.db.list_block_permissions(id).await?;
    Ok(Json(
        perms
            .into_iter()
            .map(|p| BlockPermissionDto {
                identity_id: p.identity_id.to_string(),
                permission: p.permission,
                created_at: p.created_at.to_rfc3339(),
            })
            .collect(),
    ))
}

pub async fn set_block_permission(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path(id): Path<Uuid>,
    Json(body): Json<SetBlockPermissionBody>,
) -> Result<StatusCode, ApiError> {
    let b = state.db.get_block(id).await?.ok_or(ApiError::NotFound)?;
    require_note_owner(&state, &b, &auth.0.identity_id).await?;
    if !matches!(body.permission.as_str(), "read" | "write" | "delete") {
        return Err(ApiError::BadRequest(
            "permission must be read | write | delete".into(),
        ));
    }
    state
        .db
        .upsert_block_permission(id, body.identity_id, &body.permission)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove_block_permission(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Path((id, identity_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let b = state.db.get_block(id).await?.ok_or(ApiError::NotFound)?;
    require_note_owner(&state, &b, &auth.0.identity_id).await?;
    state.db.delete_block_permission(id, identity_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
