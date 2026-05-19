//! `mcp-core` — transport-agnostic MCP server implementation for jot.
//!
//! Consumers (HTTP endpoint in `jot-server`, stdio bridge in
//! `jot-mcp-stdio`) wrap a `McpServer<O>` with the transport of their
//! choice. Tools and resources live under [`tools`] and [`resources`].

pub mod auth;
pub mod error;
pub mod ops;
pub mod resources;
pub mod scopes;
pub mod server;
pub mod tools;

#[cfg(any(test, feature = "test-support"))]
pub mod test_support;

pub use auth::AuthContext;
pub use error::McpError;
pub use ops::JotOps;
pub use server::McpServer;
