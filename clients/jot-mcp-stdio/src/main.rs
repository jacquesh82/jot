//! `jot-mcp` — stdio MCP bridge to a remote jot-server.

use anyhow::Result;
use clap::Parser;

#[derive(Parser)]
#[command(name = "jot-mcp", version)]
struct Cli {
    /// jot-server URL. Falls back to $JOT_SERVER_URL, then
    /// to ~/.config/jot/config.toml's `server_url`.
    #[arg(long)]
    server: Option<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr) // stdio is the MCP channel
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let cli = Cli::parse();
    bridge::run(cli.server).await
}

mod bridge;
mod config;
mod http_ops;
