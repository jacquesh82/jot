//! `jot login` — OAuth Authorization Code + PKCE login flow.
use crate::config::Config;
use crate::error::CliError;
use crate::oauth;

pub async fn run(server_url: Option<String>) -> Result<(), CliError> {
    let url = server_url
        .or_else(|| {
            let cfg = Config::load();
            cfg.server_url.clone()
        })
        .unwrap_or_else(|| "http://127.0.0.1:3000".to_string());

    let scope = "notes:read notes:write boards:read boards:write \
                 tasks:read tasks:write journal:read journal:write \
                 audio:read audio:write link:manage";

    let tokens = oauth::run(&url, scope)
        .await
        .map_err(|e| CliError::Other(e.to_string()))?;

    oauth::save_tokens(&tokens).map_err(|e| CliError::Other(e.to_string()))?;

    // Also persist the access token to config.toml for backward compat
    // (existing route handlers read it from there via JotClient).
    let mut config = Config::load();
    config.token = Some(tokens.access_token.clone());
    config.server_url = Some(url);
    config.save().map_err(|e| {
        eprintln!("Warning: could not persist token to config: {e}");
        CliError::Config(e.to_string())
    })?;

    eprintln!(
        "Logged in. Access token expires in {}s.",
        (tokens.expires_at - chrono::Utc::now()).num_seconds()
    );
    Ok(())
}
