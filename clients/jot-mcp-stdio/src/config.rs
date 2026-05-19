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

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub server_url: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            server_url: String::new(),
        }
    }
}

impl Config {
    pub fn load(cli_server: Option<String>) -> Result<Self> {
        let path = config_path();
        let mut cfg: Config = if path.exists() {
            let raw = std::fs::read_to_string(&path)
                .with_context(|| format!("read {}", path.display()))?;
            toml::from_str(&raw)
                .with_context(|| format!("parse {}", path.display()))?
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

    /// Read the Bearer token from `~/.config/jot/token` (written by `jot login`).
    pub fn load_token(&self) -> Result<String> {
        let path = token_path();
        std::fs::read_to_string(&path)
            .with_context(|| {
                format!(
                    "no token at {}: run `jot login` first",
                    path.display()
                )
            })
            .map(|s| s.trim().to_owned())
    }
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
