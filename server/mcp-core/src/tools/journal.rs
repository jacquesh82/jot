use crate::{auth::AuthContext, error::McpError, ops::JotOps, scopes};
use jot_protocol::journal::JournalNoteResponse;

pub async fn open_today<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
) -> Result<JournalNoteResponse, McpError> {
    if !ctx.has_scope(scopes::JOURNAL_WRITE) {
        return Err(McpError::MissingScope(scopes::JOURNAL_WRITE));
    }
    ops.open_today_journal(ctx).await
}

pub async fn list_recent<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    since: chrono::DateTime<chrono::Utc>,
) -> Result<Vec<JournalNoteResponse>, McpError> {
    if !ctx.has_scope(scopes::JOURNAL_READ) {
        return Err(McpError::MissingScope(scopes::JOURNAL_READ));
    }
    ops.list_journal(ctx, since).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{fake_ctx, FakeOps};

    #[tokio::test]
    async fn open_today_requires_journal_write() {
        let ops = FakeOps::default();
        let ctx = fake_ctx(&["journal:read"]);
        let err = open_today(&ops, &ctx).await.unwrap_err();
        assert!(matches!(err, McpError::MissingScope("journal:write")));
    }

    #[tokio::test]
    async fn list_recent_requires_journal_read() {
        let ops = FakeOps::default();
        let ctx = fake_ctx(&[]);
        let err = list_recent(&ops, &ctx, chrono::Utc::now())
            .await
            .unwrap_err();
        assert!(matches!(err, McpError::MissingScope("journal:read")));
    }
}
