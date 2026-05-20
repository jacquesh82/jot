//! Refresh-token id generation. Tokens are stored as opaque UUIDs.
use uuid::Uuid;

/// Generate a new refresh-token id.
pub fn new_id() -> Uuid {
    Uuid::new_v4()
}
