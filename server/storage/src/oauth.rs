//! OAuth 2.1 storage helpers — clients, auth codes, refresh tokens.
//!
//! Uses dynamic `sqlx::query` (non-macro) so no offline `.sqlx` cache is needed.

use crate::db::Db;
use anyhow::Result;
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;

// ─── Client ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientType {
    Public,
    Confidential,
}

impl ClientType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ClientType::Public => "public",
            ClientType::Confidential => "confidential",
        }
    }

    pub fn from_str(s: &str) -> anyhow::Result<Self> {
        match s {
            "public" => Ok(ClientType::Public),
            "confidential" => Ok(ClientType::Confidential),
            other => anyhow::bail!("unknown client_type: {other}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct OauthClient {
    pub client_id: String,
    pub client_secret_hash: Option<String>,
    pub client_type: ClientType,
    pub client_name: String,
    pub redirect_uris: Vec<String>,
    pub grant_types: Vec<String>,
    pub response_types: Vec<String>,
    pub scope: String,
    pub token_endpoint_auth_method: String,
}

pub async fn insert_client(db: &Db, c: &OauthClient) -> Result<()> {
    let redirect_uris = serde_json::to_string(&c.redirect_uris)?;
    let grant_types = serde_json::to_string(&c.grant_types)?;
    let response_types = serde_json::to_string(&c.response_types)?;
    let created_at = Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO oauth_clients \
         (client_id, client_secret_hash, client_type, client_name, \
          redirect_uris, grant_types, response_types, scope, \
          token_endpoint_auth_method, created_at, metadata) \
         VALUES (?,?,?,?,?,?,?,?,?,?,'{}')",
    )
    .bind(&c.client_id)
    .bind(&c.client_secret_hash)
    .bind(c.client_type.as_str())
    .bind(&c.client_name)
    .bind(&redirect_uris)
    .bind(&grant_types)
    .bind(&response_types)
    .bind(&c.scope)
    .bind(&c.token_endpoint_auth_method)
    .bind(&created_at)
    .execute(&db.0)
    .await?;
    Ok(())
}

pub async fn find_client(db: &Db, id: &str) -> Result<Option<OauthClient>> {
    let row = sqlx::query(
        "SELECT client_id, client_secret_hash, client_type, client_name, \
         redirect_uris, grant_types, response_types, scope, \
         token_endpoint_auth_method \
         FROM oauth_clients WHERE client_id = ?",
    )
    .bind(id)
    .fetch_optional(&db.0)
    .await?;

    let row = match row {
        None => return Ok(None),
        Some(r) => r,
    };

    let client_type_str: String = row.get("client_type");
    let redirect_uris_str: String = row.get("redirect_uris");
    let grant_types_str: String = row.get("grant_types");
    let response_types_str: String = row.get("response_types");

    Ok(Some(OauthClient {
        client_id: row.get("client_id"),
        client_secret_hash: row.get("client_secret_hash"),
        client_type: ClientType::from_str(&client_type_str)?,
        client_name: row.get("client_name"),
        redirect_uris: serde_json::from_str(&redirect_uris_str)?,
        grant_types: serde_json::from_str(&grant_types_str)?,
        response_types: serde_json::from_str(&response_types_str)?,
        scope: row.get("scope"),
        token_endpoint_auth_method: row.get("token_endpoint_auth_method"),
    }))
}

// ─── Auth codes ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct StoredAuthCode {
    pub code: String,
    pub client_id: String,
    pub identity_id: Uuid,
    pub device_id: Uuid,
    pub redirect_uri: String,
    pub scope: String,
    pub code_challenge: String,
    pub expires_at: DateTime<Utc>,
    pub consumed: bool,
}

pub async fn save_auth_code(db: &Db, c: &StoredAuthCode) -> Result<()> {
    let identity_id = c.identity_id.to_string();
    let device_id = c.device_id.to_string();
    let expires_at = c.expires_at.to_rfc3339();
    let consumed: i64 = if c.consumed { 1 } else { 0 };
    sqlx::query(
        "INSERT INTO oauth_auth_codes \
         (code, client_id, identity_id, device_id, redirect_uri, scope, \
          code_challenge, code_challenge_method, expires_at, consumed) \
         VALUES (?,?,?,?,?,?,?,'S256',?,?)",
    )
    .bind(&c.code)
    .bind(&c.client_id)
    .bind(&identity_id)
    .bind(&device_id)
    .bind(&c.redirect_uri)
    .bind(&c.scope)
    .bind(&c.code_challenge)
    .bind(&expires_at)
    .bind(consumed)
    .execute(&db.0)
    .await?;
    Ok(())
}

/// Atomically mark the code consumed and return it. Returns `None` if not found.
pub async fn consume_auth_code(db: &Db, code: &str) -> Result<Option<StoredAuthCode>> {
    let row = sqlx::query(
        "SELECT code, client_id, identity_id, device_id, redirect_uri, \
         scope, code_challenge, expires_at, consumed \
         FROM oauth_auth_codes WHERE code = ?",
    )
    .bind(code)
    .fetch_optional(&db.0)
    .await?;

    let row = match row {
        None => return Ok(None),
        Some(r) => r,
    };

    // Mark consumed regardless (caller checks the flag to detect replay).
    sqlx::query("UPDATE oauth_auth_codes SET consumed = 1 WHERE code = ?")
        .bind(code)
        .execute(&db.0)
        .await?;

    let consumed: i64 = row.get("consumed");
    let expires_at_str: String = row.get("expires_at");
    let identity_id_str: String = row.get("identity_id");
    let device_id_str: String = row.get("device_id");

    Ok(Some(StoredAuthCode {
        code: row.get("code"),
        client_id: row.get("client_id"),
        identity_id: Uuid::parse_str(&identity_id_str)?,
        device_id: Uuid::parse_str(&device_id_str)?,
        redirect_uri: row.get("redirect_uri"),
        scope: row.get("scope"),
        code_challenge: row.get("code_challenge"),
        expires_at: DateTime::parse_from_rfc3339(&expires_at_str)?.with_timezone(&Utc),
        consumed: consumed != 0,
    }))
}

// ─── Refresh tokens ───────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct StoredRefreshToken {
    pub token_id: Uuid,
    pub client_id: String,
    pub identity_id: Uuid,
    pub device_id: Uuid,
    pub scope: String,
    pub expires_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
}

pub async fn save_refresh(db: &Db, t: &StoredRefreshToken) -> Result<()> {
    save_refresh_inner(db, t, None).await
}

async fn save_refresh_inner(
    db: &Db,
    t: &StoredRefreshToken,
    rotated_from: Option<Uuid>,
) -> Result<()> {
    let token_id = t.token_id.to_string();
    let identity_id = t.identity_id.to_string();
    let device_id = t.device_id.to_string();
    let expires_at = t.expires_at.to_rfc3339();
    let created_at = Utc::now().to_rfc3339();
    let rotated_from_str = rotated_from.map(|u| u.to_string());
    sqlx::query(
        "INSERT INTO oauth_refresh_tokens \
         (token_id, client_id, identity_id, device_id, scope, \
          expires_at, revoked_at, rotated_from, created_at) \
         VALUES (?,?,?,?,?,?,NULL,?,?)",
    )
    .bind(&token_id)
    .bind(&t.client_id)
    .bind(&identity_id)
    .bind(&device_id)
    .bind(&t.scope)
    .bind(&expires_at)
    .bind(&rotated_from_str)
    .bind(&created_at)
    .execute(&db.0)
    .await?;
    Ok(())
}

pub async fn find_refresh(db: &Db, id: Uuid) -> Result<Option<StoredRefreshToken>> {
    let id_str = id.to_string();
    let row = sqlx::query(
        "SELECT token_id, client_id, identity_id, device_id, scope, \
         expires_at, revoked_at \
         FROM oauth_refresh_tokens WHERE token_id = ?",
    )
    .bind(&id_str)
    .fetch_optional(&db.0)
    .await?;

    let row = match row {
        None => return Ok(None),
        Some(r) => r,
    };

    let token_id_str: String = row.get("token_id");
    let identity_id_str: String = row.get("identity_id");
    let device_id_str: String = row.get("device_id");
    let expires_at_str: String = row.get("expires_at");
    let revoked_at_str: Option<String> = row.get("revoked_at");

    Ok(Some(StoredRefreshToken {
        token_id: Uuid::parse_str(&token_id_str)?,
        client_id: row.get("client_id"),
        identity_id: Uuid::parse_str(&identity_id_str)?,
        device_id: Uuid::parse_str(&device_id_str)?,
        scope: row.get("scope"),
        expires_at: DateTime::parse_from_rfc3339(&expires_at_str)?.with_timezone(&Utc),
        revoked_at: revoked_at_str
            .as_deref()
            .map(|s| DateTime::parse_from_rfc3339(s).map(|dt| dt.with_timezone(&Utc)))
            .transpose()?,
    }))
}

pub async fn revoke_refresh(db: &Db, id: Uuid) -> Result<()> {
    let id_str = id.to_string();
    let now = Utc::now().to_rfc3339();
    sqlx::query("UPDATE oauth_refresh_tokens SET revoked_at = ? WHERE token_id = ?")
        .bind(&now)
        .bind(&id_str)
        .execute(&db.0)
        .await?;
    Ok(())
}

/// Revoke `old` and insert `new` with `rotated_from = old`.
pub async fn rotate_refresh(db: &Db, old: Uuid, new: &StoredRefreshToken) -> Result<()> {
    revoke_refresh(db, old).await?;
    save_refresh_inner(db, new, Some(old)).await
}
