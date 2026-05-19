use std::collections::BTreeSet;

/// Identity + scopes attached to a single MCP session. Populated by the
/// transport (HTTP extracts from Authorization header, stdio from a
/// keyring-loaded token).
#[derive(Debug, Clone)]
pub struct AuthContext {
    pub identity_id: uuid::Uuid,
    pub device_id: uuid::Uuid,
    pub scopes: BTreeSet<String>,
}

impl AuthContext {
    pub fn has_scope(&self, scope: &str) -> bool {
        self.scopes.contains(scope)
            || self.scopes.contains("*")
            || self.scopes.contains("mcp:*")
    }
}
