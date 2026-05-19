// Note: run with `cargo test -p mcp-core --features test-support`
// or rely on unit tests in src/ which compile with cfg(test).

use mcp_core::{
    test_support::{fake_ctx, FakeOps},
    McpServer,
};
use rmcp::ServerHandler;
use std::sync::Arc;

#[tokio::test]
async fn get_info_returns_jot_server_name() {
    let server = McpServer::new(Arc::new(FakeOps::default()), || fake_ctx(&["mcp:*"]));
    let info = server.get_info();
    assert_eq!(info.server_info.name, "jot");
}

#[tokio::test]
async fn capabilities_include_tools_and_resources() {
    let server = McpServer::new(Arc::new(FakeOps::default()), || fake_ctx(&["mcp:*"]));
    let info = server.get_info();
    assert!(
        info.capabilities.tools.is_some(),
        "tools capability must be enabled"
    );
    assert!(
        info.capabilities.resources.is_some(),
        "resources capability must be enabled"
    );
}
