//! `jot-protocol` — wire-format data types shared between the jot
//! server (HTTP and MCP) and every client (CLI, TUI, web, Android,
//! MCP stdio).
//!
//! This crate must have no runtime dependencies on `axum`, `sqlx`,
//! `tokio`, or any framework. Only pure data + serde derives.

pub mod error;
pub mod version;

// Domain modules — populated by later tasks.
pub mod auth;
pub mod blocks;
pub mod board_keys;
pub mod board_shares;
pub mod boards;
pub mod devices;
pub mod embeddings;
pub mod health;
pub mod identity;
pub mod invites;
pub mod journal;
pub mod link;
pub mod notes;
pub mod pages;
pub mod register;
pub mod shares;
pub mod suggestions;
pub mod tags;
pub mod mcp;

pub use error::{ApiErrorCode, ApiErrorResponse};
pub use version::PROTOCOL_VERSION;
