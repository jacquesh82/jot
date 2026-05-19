use crate::{auth::AuthContext, error::McpError, ops::JotOps, scopes};
use uuid::Uuid;

pub async fn download<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    note_id: Uuid,
) -> Result<Vec<u8>, McpError> {
    if !ctx.has_scope(scopes::AUDIO_READ) {
        return Err(McpError::MissingScope(scopes::AUDIO_READ));
    }
    ops.download_blob(ctx, note_id).await
}

pub async fn upload<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    note_id: Uuid,
    bytes: Vec<u8>,
) -> Result<(), McpError> {
    if !ctx.has_scope(scopes::AUDIO_WRITE) {
        return Err(McpError::MissingScope(scopes::AUDIO_WRITE));
    }
    ops.upload_blob(ctx, note_id, bytes).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{fake_ctx, FakeOps};

    #[tokio::test]
    async fn download_requires_audio_read() {
        let ops = FakeOps::default();
        let ctx = fake_ctx(&[]);
        let err = download(&ops, &ctx, Uuid::new_v4()).await.unwrap_err();
        assert!(matches!(err, McpError::MissingScope("audio:read")));
    }

    #[tokio::test]
    async fn upload_requires_audio_write() {
        let ops = FakeOps::default();
        let ctx = fake_ctx(&["audio:read"]);
        let err = upload(&ops, &ctx, Uuid::new_v4(), vec![])
            .await
            .unwrap_err();
        assert!(matches!(err, McpError::MissingScope("audio:write")));
    }
}
