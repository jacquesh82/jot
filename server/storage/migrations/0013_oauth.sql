CREATE TABLE IF NOT EXISTS oauth_clients (
    client_id           TEXT PRIMARY KEY NOT NULL,
    client_secret_hash  TEXT,                -- argon2; NULL for public clients
    client_type         TEXT NOT NULL,       -- 'public' | 'confidential'
    client_name         TEXT NOT NULL,
    redirect_uris       TEXT NOT NULL,       -- JSON array of strings
    grant_types         TEXT NOT NULL,       -- JSON array
    response_types      TEXT NOT NULL,       -- JSON array
    scope               TEXT NOT NULL,       -- space-separated, default offer
    token_endpoint_auth_method TEXT NOT NULL,-- 'none' | 'client_secret_post'
    created_at          TEXT NOT NULL,
    metadata            TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE IF NOT EXISTS oauth_auth_codes (
    code                TEXT PRIMARY KEY NOT NULL,
    client_id           TEXT NOT NULL REFERENCES oauth_clients(client_id) ON DELETE CASCADE,
    identity_id         TEXT NOT NULL,
    device_id           TEXT NOT NULL,
    redirect_uri        TEXT NOT NULL,
    scope               TEXT NOT NULL,
    code_challenge      TEXT NOT NULL,       -- S256 challenge value
    code_challenge_method TEXT NOT NULL,     -- always 'S256' in our impl
    expires_at          TEXT NOT NULL,
    consumed            INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_oauth_auth_codes_client
    ON oauth_auth_codes(client_id);

CREATE TABLE IF NOT EXISTS oauth_refresh_tokens (
    token_id            TEXT PRIMARY KEY NOT NULL,    -- UUID
    client_id           TEXT NOT NULL REFERENCES oauth_clients(client_id) ON DELETE CASCADE,
    identity_id         TEXT NOT NULL,
    device_id           TEXT NOT NULL,
    scope               TEXT NOT NULL,
    expires_at          TEXT NOT NULL,
    revoked_at          TEXT,
    rotated_from        TEXT REFERENCES oauth_refresh_tokens(token_id) ON DELETE SET NULL,
    created_at          TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_oauth_refresh_identity
    ON oauth_refresh_tokens(identity_id, revoked_at);
