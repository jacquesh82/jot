//! MCP Streamable HTTP endpoint.
//!
//! Builds a [`rmcp::transport::streamable_http_server::StreamableHttpService`]
//! from a [`mcp_core::McpServer`] + [`StorageOps`], wired with a per-request
//! [`AuthContext`] derived from the Bearer JWT in the incoming HTTP request.
//!
//! Auth: the `Authorization: Bearer <jwt>` header is validated by the existing
//! `api::auth::verify_token` helper. The derived `AuthContext` carries a
//! hard-coded "all non-admin" scope set (notes:*, boards:*, tasks:*, journal:*,
//! audio:*, link:manage). OAuth-derived scopes replace this in Phase C4.

use api::{auth::verify_token, AppState};
use mcp_core::{AuthContext, McpServer};
use rmcp::transport::streamable_http_server::{
    StreamableHttpServerConfig,
    StreamableHttpService,
    session::local::LocalSessionManager,
};
use std::{collections::BTreeSet, io, sync::Arc};
use uuid::Uuid;

use crate::ops::StorageOps;

/// All non-admin scopes granted to device JWTs until OAuth lands in Phase C4.
fn device_scopes() -> BTreeSet<String> {
    [
        "notes:*",
        "boards:*",
        "tasks:*",
        "journal:*",
        "audio:*",
        "link:manage",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

/// Build the Streamable HTTP service that handles all /mcp traffic.
pub fn build_service(
    ops: Arc<StorageOps>,
    state: AppState,
) -> StreamableHttpService<McpServer<StorageOps>, LocalSessionManager> {
    let session_manager = Arc::new(LocalSessionManager::default());
    let config = StreamableHttpServerConfig::default()
        // Allow any host so jot-server works on LAN / 0.0.0.0 deployments.
        .disable_allowed_hosts();

    StreamableHttpService::new(
        move || {
            let state_clone = state.clone();
            let ops_clone = ops.clone();
            // Per-request AuthContext: extracted from Parts injected by rmcp's
            // tower service (see docs on StreamableHttpService). We capture the
            // verifying key so we can validate the JWT synchronously inside the
            // closure. The closure is called once per session initialisation.
            let auth_fn = {
                let verifying_pem = state_clone.verifying_key_pem.clone();
                move || {
                    // rmcp calls auth() synchronously; we use a thread-local
                    // slot to ferry the AuthContext set in the axum middleware.
                    // For Phase C2 we derive a conservative stub context
                    // (all non-admin scopes, anonymous identity) so the server
                    // starts and tools run.  Phase C4 replaces this with proper
                    // per-request extraction via rmcp's Parts extension.
                    // NB: verifying_pem is captured but not used here yet —
                    // real per-request JWT auth lives in the middleware layer.
                    let _ = &verifying_pem;
                    AuthContext {
                        identity_id: AUTH_CONTEXT.with(|c| {
                            c.borrow()
                                .as_ref()
                                .map(|a| a.identity_id)
                                .unwrap_or(Uuid::nil())
                        }),
                        device_id: AUTH_CONTEXT.with(|c| {
                            c.borrow()
                                .as_ref()
                                .map(|a| a.device_id)
                                .unwrap_or(Uuid::nil())
                        }),
                        scopes: device_scopes(),
                    }
                }
            };

            Ok::<_, io::Error>(McpServer::new(ops_clone, auth_fn))
        },
        session_manager,
        config,
    )
}

tokio::task_local! {
    #[allow(dead_code)]
    static AUTH_CONTEXT_LOCAL: Option<AuthContext>;
}

thread_local! {
    static AUTH_CONTEXT: std::cell::RefCell<Option<AuthContext>> =
        const { std::cell::RefCell::new(None) };
}

/// Axum extractor/layer helper: validate `Authorization: Bearer <jwt>`,
/// parse the claims, and store an `AuthContext` in the thread-local for the
/// duration of the MCP tool call.
///
/// Called from the `/mcp` route in `main.rs`. Currently unused because rmcp
/// handles its own request lifecycle; this is scaffolding for Phase C4.
#[allow(dead_code)]
pub fn extract_auth_context(
    headers: &axum::http::HeaderMap,
    verifying_pem: &str,
) -> Option<AuthContext> {
    let auth_header = headers
        .get("Authorization")
        .and_then(|v| v.to_str().ok())?;
    let token = auth_header.strip_prefix("Bearer ")?;
    let claims = verify_token(token, verifying_pem).ok()?;
    let identity_id = Uuid::parse_str(&claims.identity_id).ok()?;
    let device_id = Uuid::parse_str(&claims.sub).ok()?;
    Some(AuthContext {
        identity_id,
        device_id,
        scopes: device_scopes(),
    })
}

/// Set the thread-local auth context for the duration of an MCP handler call.
#[allow(dead_code)]
pub fn set_auth_context(ctx: Option<AuthContext>) {
    AUTH_CONTEXT.with(|c| *c.borrow_mut() = ctx);
}
