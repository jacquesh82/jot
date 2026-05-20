//! Wire the stdio MCP transport to `McpServer<HttpOps>`.

use anyhow::Result;
use mcp_core::{AuthContext, McpServer};
use std::{collections::BTreeSet, sync::Arc};
use uuid::Uuid;

pub async fn run(cli_server: Option<String>) -> Result<()> {
    let cfg = crate::config::Config::load(cli_server)?;
    let token = cfg.load_token_with_refresh().await?;
    let ops = Arc::new(crate::http_ops::HttpOps::new(
        cfg.server_url.clone(),
        token.clone(),
    )?);

    let auth = parse_auth(&token)?;
    let server = McpServer::new(ops, move || auth.clone());

    // Use rmcp stdio transport: (stdin, stdout).
    let transport = rmcp::transport::stdio();
    let running = rmcp::serve_server(server, transport).await?;
    running.waiting().await.ok();
    Ok(())
}

fn parse_auth(token: &str) -> Result<AuthContext> {
    use jsonwebtoken::dangerous::insecure_decode;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct Claims {
        /// device_id in the JWT `sub` field
        sub: String,
        identity_id: String,
    }

    // `jot-mcp` does not verify the signature — that is `jot-server`'s job.
    // We only decode the payload to extract IDs for `AuthContext`.
    let token_data = insecure_decode::<Claims>(token)?;
    let c = token_data.claims;

    let device_id = c.sub.parse::<Uuid>().unwrap_or_else(|_| Uuid::nil());
    let identity_id = c
        .identity_id
        .parse::<Uuid>()
        .unwrap_or_else(|_| Uuid::nil());

    let scopes: BTreeSet<String> = [
        "notes:read",
        "notes:write",
        "boards:read",
        "boards:write",
        "tasks:read",
        "tasks:write",
        "journal:read",
        "journal:write",
        "audio:read",
        "audio:write",
        "link:manage",
    ]
    .into_iter()
    .map(String::from)
    .collect();

    Ok(AuthContext {
        identity_id,
        device_id,
        scopes,
    })
}
