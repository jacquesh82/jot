CREATE TABLE IF NOT EXISTS block_comments (
    id          TEXT PRIMARY KEY,
    block_id    TEXT NOT NULL,
    author_id   TEXT NOT NULL,
    content     BLOB NOT NULL,
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL,
    FOREIGN KEY (block_id) REFERENCES blocks(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_block_comments_block_time ON block_comments(block_id, created_at ASC);
