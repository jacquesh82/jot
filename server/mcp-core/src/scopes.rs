//! OAuth-style scope names. Keep these in sync with the AS metadata
//! served by `jot-server` (Phase C4).

pub const NOTES_READ: &str = "notes:read";
pub const NOTES_WRITE: &str = "notes:write";
pub const BOARDS_READ: &str = "boards:read";
pub const BOARDS_WRITE: &str = "boards:write";
pub const TASKS_READ: &str = "tasks:read";
pub const TASKS_WRITE: &str = "tasks:write";
pub const JOURNAL_READ: &str = "journal:read";
pub const JOURNAL_WRITE: &str = "journal:write";
pub const AUDIO_READ: &str = "audio:read";
pub const AUDIO_WRITE: &str = "audio:write";
pub const LINK_MANAGE: &str = "link:manage";
pub const IDENTITY_MANAGE: &str = "identity:manage";

pub const MCP_ALL: &str = "mcp:*";
pub const ADMIN: &str = "*";
