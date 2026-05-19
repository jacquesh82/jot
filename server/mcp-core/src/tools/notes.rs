use crate::{auth::AuthContext, error::McpError, ops::JotOps, scopes};
use jot_protocol::{
    mcp::{DeleteNoteArgs, GetNoteArgs, SearchArgs},
    notes::{CreateNoteBody, NoteMetadata, NotesQuery, PatchNoteBody},
    suggestions::SuggestionHit,
};
use uuid::Uuid;

pub async fn search<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    args: SearchArgs,
) -> Result<Vec<SuggestionHit>, McpError> {
    if !ctx.has_scope(scopes::NOTES_READ) {
        return Err(McpError::MissingScope(scopes::NOTES_READ));
    }
    ops.search(ctx, args.query, args.limit).await
}

pub async fn list_notes<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    q: NotesQuery,
) -> Result<Vec<NoteMetadata>, McpError> {
    if !ctx.has_scope(scopes::NOTES_READ) {
        return Err(McpError::MissingScope(scopes::NOTES_READ));
    }
    ops.list_notes(ctx, q).await
}

pub async fn get_note<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    args: GetNoteArgs,
) -> Result<NoteMetadata, McpError> {
    if !ctx.has_scope(scopes::NOTES_READ) {
        return Err(McpError::MissingScope(scopes::NOTES_READ));
    }
    ops.get_note(ctx, args.id).await
}

pub async fn create_note<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    body: CreateNoteBody,
) -> Result<NoteMetadata, McpError> {
    if !ctx.has_scope(scopes::NOTES_WRITE) {
        return Err(McpError::MissingScope(scopes::NOTES_WRITE));
    }
    ops.create_note(ctx, body).await
}

pub async fn patch_note<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    id: Uuid,
    body: PatchNoteBody,
) -> Result<NoteMetadata, McpError> {
    if !ctx.has_scope(scopes::NOTES_WRITE) {
        return Err(McpError::MissingScope(scopes::NOTES_WRITE));
    }
    ops.patch_note(ctx, id, body).await
}

pub async fn delete_note<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    args: DeleteNoteArgs,
) -> Result<(), McpError> {
    if !ctx.has_scope(scopes::NOTES_WRITE) {
        return Err(McpError::MissingScope(scopes::NOTES_WRITE));
    }
    ops.delete_note(ctx, args.id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{fake_ctx, FakeOps};

    #[tokio::test]
    async fn search_requires_notes_read() {
        let ops = FakeOps::default();
        let ctx = fake_ctx(&[]);
        let err = search(
            &ops,
            &ctx,
            SearchArgs {
                query: "x".into(),
                limit: 10,
            },
        )
        .await
        .unwrap_err();
        assert!(matches!(err, McpError::MissingScope("notes:read")));
    }

    #[tokio::test]
    async fn search_passes_with_scope() {
        let ops = FakeOps::default();
        let ctx = fake_ctx(&["notes:read"]);
        let hits = search(
            &ops,
            &ctx,
            SearchArgs {
                query: "x".into(),
                limit: 10,
            },
        )
        .await
        .unwrap();
        assert!(hits.is_empty());
    }

    #[tokio::test]
    async fn create_note_requires_notes_write() {
        let ops = FakeOps::default();
        let ctx = fake_ctx(&["notes:read"]);
        let err = create_note(
            &ops,
            &ctx,
            CreateNoteBody {
                note_type: "text".into(),
                color: None,
                board_id: uuid::Uuid::new_v4(),
                position: None,
                blob_key: "key".into(),
                size: 0,
                snippet: None,
            },
        )
        .await
        .unwrap_err();
        assert!(matches!(err, McpError::MissingScope("notes:write")));
    }
}
