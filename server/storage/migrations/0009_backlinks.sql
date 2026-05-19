ALTER TABLE boards ADD COLUMN board_kind TEXT NOT NULL DEFAULT 'regular';

ALTER TABLE identities ADD COLUMN embeddings_enabled INTEGER NOT NULL DEFAULT 0;

CREATE TABLE IF NOT EXISTS block_embeddings (
    block_id      TEXT PRIMARY KEY,
    embedding_id  TEXT NOT NULL,
    text_hash     TEXT NOT NULL,
    updated_at    TEXT NOT NULL,
    FOREIGN KEY (block_id) REFERENCES blocks(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_block_embeddings_hash ON block_embeddings(text_hash);

CREATE INDEX IF NOT EXISTS idx_boards_kind ON boards(identity_id, board_kind);
