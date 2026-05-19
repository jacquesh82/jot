CREATE TABLE IF NOT EXISTS block_versions (
    id           TEXT PRIMARY KEY,
    block_id     TEXT NOT NULL,
    block_type   TEXT NOT NULL,
    content      BLOB NOT NULL,
    metadata     BLOB,
    created_at   TEXT NOT NULL,
    FOREIGN KEY (block_id) REFERENCES blocks(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_block_versions_block_time ON block_versions(block_id, created_at DESC);
