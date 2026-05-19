//! `jot mcp install` — register `jot-mcp` with the local MCP host.

use serde_json::{json, Value};
use std::{fs, path::PathBuf};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(clap::ValueEnum, Clone, Copy, Debug)]
pub enum Target {
    ClaudeDesktop,
    ClaudeCode,
}

pub fn run(target: Target, server: Option<String>) -> Result<()> {
    let exe = which::which("jot-mcp")
        .map_err(|_| "jot-mcp binary not found in $PATH — install it first")?;
    let server_url = server.unwrap_or_else(|| "http://127.0.0.1:3000".into());
    let entry = json!({
        "command": exe.to_string_lossy(),
        "args": ["--server", server_url],
    });
    let config_path = config_path_for(target)?;
    let mut cfg: Value = if config_path.exists() {
        serde_json::from_str(&fs::read_to_string(&config_path)?)
            .unwrap_or_else(|_| json!({}))
    } else {
        json!({})
    };
    cfg["mcpServers"]["jot"] = entry;
    fs::create_dir_all(config_path.parent().unwrap())?;
    fs::write(&config_path, serde_json::to_string_pretty(&cfg)?)?;
    println!("Installed jot MCP server in {}", config_path.display());
    Ok(())
}

fn config_path_for(target: Target) -> Result<PathBuf> {
    let home = dirs::home_dir().ok_or("cannot determine home directory")?;
    Ok(match target {
        Target::ClaudeDesktop => {
            #[cfg(target_os = "macos")]
            {
                home.join("Library/Application Support/Claude/claude_desktop_config.json")
            }
            #[cfg(target_os = "linux")]
            {
                home.join(".config/Claude/claude_desktop_config.json")
            }
            #[cfg(target_os = "windows")]
            {
                home.join("AppData/Roaming/Claude/claude_desktop_config.json")
            }
        }
        Target::ClaudeCode => home.join(".config/claude-code/mcp.json"),
    })
}
