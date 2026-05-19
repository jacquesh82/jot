use crate::{auth::AuthContext, error::McpError, ops::JotOps, scopes};
use jot_protocol::{
    blocks::{BlockDto, CreateBlockBody, MoveBlockBody, PatchBlockBody},
    mcp::AppendBlockArgs,
};
use uuid::Uuid;

pub async fn list_blocks<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    note_id: Uuid,
) -> Result<Vec<BlockDto>, McpError> {
    if !ctx.has_scope(scopes::NOTES_READ) {
        return Err(McpError::MissingScope(scopes::NOTES_READ));
    }
    ops.list_blocks(ctx, note_id).await
}

pub async fn append_block<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    args: AppendBlockArgs,
) -> Result<BlockDto, McpError> {
    if !ctx.has_scope(scopes::NOTES_WRITE) {
        return Err(McpError::MissingScope(scopes::NOTES_WRITE));
    }
    let body = CreateBlockBody {
        parent_id: None,
        position: None,
        block_type: args.block_type,
        content_b64: args.content_b64,
        metadata_b64: None,
    };
    ops.create_block(ctx, args.note_id, body).await
}

pub async fn patch_block<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    id: Uuid,
    body: PatchBlockBody,
) -> Result<BlockDto, McpError> {
    if !ctx.has_scope(scopes::NOTES_WRITE) {
        return Err(McpError::MissingScope(scopes::NOTES_WRITE));
    }
    ops.patch_block(ctx, id, body).await
}

pub async fn move_block<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    id: Uuid,
    body: MoveBlockBody,
) -> Result<BlockDto, McpError> {
    if !ctx.has_scope(scopes::NOTES_WRITE) {
        return Err(McpError::MissingScope(scopes::NOTES_WRITE));
    }
    ops.move_block(ctx, id, body).await
}

pub async fn delete_block<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    id: Uuid,
) -> Result<(), McpError> {
    if !ctx.has_scope(scopes::NOTES_WRITE) {
        return Err(McpError::MissingScope(scopes::NOTES_WRITE));
    }
    ops.delete_block(ctx, id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{fake_ctx, FakeOps};

    #[tokio::test]
    async fn list_blocks_requires_notes_read() {
        let ops = FakeOps::default();
        let ctx = fake_ctx(&[]);
        let err = list_blocks(&ops, &ctx, Uuid::new_v4()).await.unwrap_err();
        assert!(matches!(err, McpError::MissingScope("notes:read")));
    }

    #[tokio::test]
    async fn append_block_requires_notes_write() {
        let ops = FakeOps::default();
        let ctx = fake_ctx(&["notes:read"]);
        let err = append_block(
            &ops,
            &ctx,
            AppendBlockArgs {
                note_id: Uuid::new_v4(),
                content_b64: "dGVzdA==".into(),
                block_type: "text".into(),
            },
        )
        .await
        .unwrap_err();
        assert!(matches!(err, McpError::MissingScope("notes:write")));
    }
}
