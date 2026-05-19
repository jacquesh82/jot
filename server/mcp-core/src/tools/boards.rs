use crate::{auth::AuthContext, error::McpError, ops::JotOps, scopes};
use jot_protocol::{
    boards::{BoardResponse, CreateBoardBody, PatchBoardBody},
    mcp::{DeleteBoardArgs, GetBoardArgs},
};
use uuid::Uuid;

pub async fn list_boards<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
) -> Result<Vec<BoardResponse>, McpError> {
    if !ctx.has_scope(scopes::BOARDS_READ) {
        return Err(McpError::MissingScope(scopes::BOARDS_READ));
    }
    ops.list_boards(ctx).await
}

pub async fn get_board<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    args: GetBoardArgs,
) -> Result<BoardResponse, McpError> {
    if !ctx.has_scope(scopes::BOARDS_READ) {
        return Err(McpError::MissingScope(scopes::BOARDS_READ));
    }
    ops.get_board(ctx, args.id).await
}

pub async fn create_board<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    body: CreateBoardBody,
) -> Result<BoardResponse, McpError> {
    if !ctx.has_scope(scopes::BOARDS_WRITE) {
        return Err(McpError::MissingScope(scopes::BOARDS_WRITE));
    }
    ops.create_board(ctx, body).await
}

pub async fn patch_board<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    id: Uuid,
    body: PatchBoardBody,
) -> Result<BoardResponse, McpError> {
    if !ctx.has_scope(scopes::BOARDS_WRITE) {
        return Err(McpError::MissingScope(scopes::BOARDS_WRITE));
    }
    ops.patch_board(ctx, id, body).await
}

pub async fn delete_board<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    args: DeleteBoardArgs,
) -> Result<(), McpError> {
    if !ctx.has_scope(scopes::BOARDS_WRITE) {
        return Err(McpError::MissingScope(scopes::BOARDS_WRITE));
    }
    ops.delete_board(ctx, args.id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{fake_ctx, FakeOps};

    #[tokio::test]
    async fn list_boards_requires_boards_read() {
        let ops = FakeOps::default();
        let ctx = fake_ctx(&[]);
        let err = list_boards(&ops, &ctx).await.unwrap_err();
        assert!(matches!(err, McpError::MissingScope("boards:read")));
    }

    #[tokio::test]
    async fn create_board_requires_boards_write() {
        let ops = FakeOps::default();
        let ctx = fake_ctx(&["boards:read"]);
        let err = create_board(
            &ops,
            &ctx,
            CreateBoardBody {
                name: "test".into(),
                position: None,
            },
        )
        .await
        .unwrap_err();
        assert!(matches!(err, McpError::MissingScope("boards:write")));
    }
}
