//! Configuration loader for `jot-mcp`.
//!
//! Priority: `--server` CLI flag → `$JOT_SERVER_URL` env → `~/.config/jot/config.toml`.
//!
//! Token storage: plain file `~/.config/jot/token` (0600), readable by `jot login`.
//! Keyring integration is a future enhancement — omitted here to avoid Secret Service
//! dependencies in headless/CI environments.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Config {
    pub server_url: String,
}

impl Config {
    pub fn load(cli_server: Option<String>) -> Result<Self> {
        let path = config_path();
        let mut cfg: Config = if path.exists() {
            let raw = std::fs::read_to_string(&path)
                .with_context(|| format!("read {}", path.display()))?;
            toml::from_str(&raw).with_context(|| format!("parse {}", path.display()))?
        } else {
            Config::default()
        };

        if let Some(url) = cli_server {
            cfg.server_url = url;
        } else if let Ok(url) = std::env::var("JOT_SERVER_URL") {
            cfg.server_url = url;
        }

        if cfg.server_url.is_empty() {
            anyhow::bail!(
                "no jot-server URL: pass --server, set JOT_SERVER_URL, \
                 or add `server_url = \"…\"` to {}",
                path.display()
            );
        }
        Ok(cfg)
    }

    /// Read a Bearer token, trying sources in priority order:
    ///   1. `~/.config/jot/tokens.json` (OAuth, written by `jot login`).
    ///      Auto-refreshes via the stored refresh token if near expiry.
    ///   2. `~/.config/jot/token` (legacy flat file, written by older `jot login`).
    pub async fn load_token_with_refresh(&self) -> Result<String> {
        // Try tokens.json first.
        if let Ok(tokens) = load_tokens_file() {
            // Refresh if within 30 seconds of expiry.
            let now = chrono::Utc::now();
            if tokens.expires_at > now + chrono::Duration::seconds(30) {
                return Ok(tokens.access_token);
            }
            // Try to refresh.
            if let Ok(fresh) = refresh_tokens(&self.server_url, &tokens).await {
                return Ok(fresh);
            }
        }
        // Fall back to legacy flat token file.
        let path = token_path();
        std::fs::read_to_string(&path)
            .with_context(|| format!("no token at {}: run `jot login` first", path.display()))
            .map(|s| s.trim().to_owned())
    }
}

// ─── tokens.json helpers ─────────────────────────────────────────────────────

#[derive(serde::Deserialize, serde::Serialize)]
struct StoredTokens {
    access_token: String,
    refresh_token: String,
    expires_at: chrono::DateTime<chrono::Utc>,
    client_id: String,
    #[allow(dead_code)]
    scope: String,
    #[allow(dead_code)]
    server_url: String,
}

fn tokens_json_path() -> PathBuf {
    dirs::config_dir()
        .map(|d| d.join("jot").join("tokens.json"))
        .unwrap_or_else(|| PathBuf::from("jot-tokens.json"))
}

fn load_tokens_file() -> Result<StoredTokens> {
    let path = tokens_json_path();
    let raw = std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    serde_json::from_str(&raw).context("parse tokens.json")
}

#[derive(serde::Deserialize)]
struct RefreshResponse {
    access_token: String,
    refresh_token: String,
    expires_in: i64,
    #[allow(dead_code)]
    scope: String,
}

async fn refresh_tokens(server_url: &str, tokens: &StoredTokens) -> Result<String> {
    let resp: RefreshResponse = reqwest::Client::new()
        .post(format!("{server_url}/oauth/token"))
        .form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", tokens.refresh_token.as_str()),
            ("client_id", tokens.client_id.as_str()),
        ])
        .send()
        .await
        .context("refresh request")?
        .error_for_status()
        .context("refresh response")?
        .json()
        .await
        .context("parse refresh response")?;

    // Persist the new tokens.
    let new_tokens = StoredTokens {
        access_token: resp.access_token.clone(),
        refresh_token: resp.refresh_token,
        expires_at: chrono::Utc::now() + chrono::Duration::seconds(resp.expires_in),
        client_id: tokens.client_id.clone(),
        scope: tokens.scope.clone(),
        server_url: tokens.server_url.clone(),
    };
    let path = tokens_json_path();
    let _ = std::fs::write(&path, serde_json::to_string_pretty(&new_tokens)?);

    Ok(resp.access_token)
}

pub fn config_path() -> PathBuf {
    dirs::config_dir()
        .map(|d| d.join("jot").join("config.toml"))
        .unwrap_or_else(|| PathBuf::from("jot.toml"))
}

pub fn token_path() -> PathBuf {
    dirs::config_dir()
        .map(|d| d.join("jot").join("token"))
        .unwrap_or_else(|| PathBuf::from("jot-token"))
}
