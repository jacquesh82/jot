use crate::{auth::AuthContext, error::McpError, ops::JotOps, scopes};
use jot_protocol::link::{InitLinkResponse, LinkInfoResponse, LinkStatusResponse};

pub async fn link_init<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
) -> Result<InitLinkResponse, McpError> {
    if !ctx.has_scope(scopes::LINK_MANAGE) {
        return Err(McpError::MissingScope(scopes::LINK_MANAGE));
    }
    ops.link_init(ctx).await
}

pub async fn link_status<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    code: String,
) -> Result<LinkStatusResponse, McpError> {
    if !ctx.has_scope(scopes::LINK_MANAGE) {
        return Err(McpError::MissingScope(scopes::LINK_MANAGE));
    }
    ops.link_status(ctx, code).await
}

pub async fn link_info<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    code: String,
) -> Result<LinkInfoResponse, McpError> {
    if !ctx.has_scope(scopes::LINK_MANAGE) {
        return Err(McpError::MissingScope(scopes::LINK_MANAGE));
    }
    ops.link_info(ctx, code).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{fake_ctx, FakeOps};

    #[tokio::test]
    async fn link_init_requires_link_manage() {
        let ops = FakeOps::default();
        let ctx = fake_ctx(&[]);
        let err = link_init(&ops, &ctx).await.unwrap_err();
        assert!(matches!(err, McpError::MissingScope("link:manage")));
    }

    #[tokio::test]
    async fn link_status_requires_link_manage() {
        let ops = FakeOps::default();
        let ctx = fake_ctx(&["notes:read"]);
        let err = link_status(&ops, &ctx, "1234".into()).await.unwrap_err();
        assert!(matches!(err, McpError::MissingScope("link:manage")));
    }
}
