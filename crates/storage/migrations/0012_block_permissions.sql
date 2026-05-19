CREATE TABLE IF NOT EXISTS block_permissions (
    id           TEXT PRIMARY KEY,
    block_id     TEXT NOT NULL,
    identity_id  TEXT NOT NULL,
    permission   TEXT NOT NULL CHECK (permission IN ('read','write','delete')),
    created_at   TEXT NOT NULL,
    FOREIGN KEY (block_id) REFERENCES blocks(id) ON DELETE CASCADE,
    UNIQUE (block_id, identity_id)
);
CREATE INDEX IF NOT EXISTS idx_block_permissions_block ON block_permissions(block_id);
CREATE INDEX IF NOT EXISTS idx_block_permissions_identity ON block_permissions(identity_id);
