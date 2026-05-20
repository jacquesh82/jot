//! OAuth Authorization Code + PKCE flow for jot-cli.
//!
//! Flow:
//!   1. Dynamically register a client (cached in ~/.config/jot/oauth_client.json).
//!   2. Generate a PKCE S256 pair and bind a random localhost port.
//!   3. Open the browser at /oauth/authorize.
//!   4. Spin up a one-shot TCP listener that accepts the redirect callback.
//!   5. Exchange the code for tokens at /oauth/token.
//!   6. Persist tokens to ~/.config/jot/tokens.json.

use anyhow::{Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::{DateTime, Duration, Utc};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader},
    net::TcpListener,
    path::PathBuf,
};

// ─── Persisted token file ────────────────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct StoredTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: DateTime<Utc>,
    pub scope: String,
    pub client_id: String,
    pub server_url: String,
}

fn tokens_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("jot")
        .join("tokens.json")
}

#[allow(dead_code)]
pub fn load_tokens() -> Result<StoredTokens> {
    let path = tokens_path();
    let data = std::fs::read_to_string(&path)
        .with_context(|| format!("no tokens at {}: run `jot login` first", path.display()))?;
    serde_json::from_str(&data).context("parse tokens.json")
}

pub fn save_tokens(tokens: &StoredTokens) -> Result<()> {
    let path = tokens_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let data = serde_json::to_string_pretty(tokens)?;
    std::fs::write(&path, data).with_context(|| format!("write {}", path.display()))
}

// ─── Registered client cache ─────────────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize)]
struct CachedClient {
    client_id: String,
    server_url: String,
}

fn client_cache_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("jot")
        .join("oauth_client.json")
}

#[derive(Debug, Deserialize)]
struct RegisterResponse {
    client_id: String,
}

#[allow(dead_code)]
async fn ensure_registered(server_url: &str) -> Result<String> {
    let cache_path = client_cache_path();
    // Use cached client if it matches the same server.
    if cache_path.exists() {
        if let Ok(data) = std::fs::read_to_string(&cache_path) {
            if let Ok(cached) = serde_json::from_str::<CachedClient>(&data) {
                if cached.server_url == server_url {
                    return Ok(cached.client_id);
                }
            }
        }
    }

    let redirect_uri = "http://127.0.0.1:0/cb"; // placeholder; real port chosen per-login
    let resp: RegisterResponse = reqwest::Client::new()
        .post(format!("{server_url}/oauth/register"))
        .json(&serde_json::json!({
            "client_name": "jot-cli",
            "redirect_uris": [redirect_uri],
            "grant_types": ["authorization_code", "refresh_token"],
        }))
        .send()
        .await
        .context("register request")?
        .error_for_status()
        .context("register response")?
        .json()
        .await
        .context("parse register response")?;

    let cached = CachedClient {
        client_id: resp.client_id.clone(),
        server_url: server_url.to_string(),
    };
    if let Some(parent) = cache_path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    std::fs::write(&cache_path, serde_json::to_string(&cached)?).ok();

    Ok(resp.client_id)
}

// ─── PKCE helpers ────────────────────────────────────────────────────────────

fn random_url_safe(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    rand::thread_rng().fill_bytes(&mut buf);
    URL_SAFE_NO_PAD.encode(buf)
}

fn s256_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

// ─── Callback listener ───────────────────────────────────────────────────────

/// Spin up a one-shot HTTP listener, return the `code` from the first request.
fn wait_for_callback(listener: TcpListener, expected_state: &str) -> Result<String> {
    let (stream, _) = listener.accept().context("accept callback")?;
    let mut reader = BufReader::new(&stream);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;

    // Parse "GET /cb?code=...&state=... HTTP/1.1"
    let path = request_line
        .split_whitespace()
        .nth(1)
        .context("missing path in request")?;
    let url = url::Url::parse(&format!("http://localhost{path}")).context("parse callback URL")?;

    let params: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();

    if let Some(err) = params.get("error") {
        anyhow::bail!("authorization denied: {err}");
    }

    let state = params.get("state").map(|s| s.as_str()).unwrap_or("");
    if state != expected_state {
        anyhow::bail!("state mismatch: CSRF check failed");
    }

    let code = params
        .get("code")
        .context("no `code` in callback")?
        .to_string();

    // Send a minimal HTTP response so the browser doesn't hang.
    let body = "<html><body><h1>Authorized. You may close this tab.</h1></body></html>";
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\r\n{}",
        body.len(),
        body
    );
    use std::io::Write as _;
    let mut stream_write = &stream;
    let _ = stream_write.write_all(response.as_bytes());

    Ok(code)
}

// ─── Token-endpoint response ─────────────────────────────────────────────────

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: String,
    expires_in: i64,
    scope: String,
}

// ─── Public API ──────────────────────────────────────────────────────────────

/// Run the full Authorization Code + PKCE flow. Returns the token set.
pub async fn run(server_url: &str, scope: &str) -> Result<StoredTokens> {
    // Bind the callback listener first so we know the port.
    let listener = TcpListener::bind("127.0.0.1:0").context("bind callback listener")?;
    let port = listener.local_addr()?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}/cb");

    // Register with the real redirect URI each login (generates a fresh client_id).
    let new_client: RegisterResponse = reqwest::Client::new()
        .post(format!("{server_url}/oauth/register"))
        .json(&serde_json::json!({
            "client_name": "jot-cli",
            "redirect_uris": [redirect_uri],
            "grant_types": ["authorization_code", "refresh_token"],
        }))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let client_id = new_client.client_id;

    let verifier = random_url_safe(32);
    let challenge = s256_challenge(&verifier);
    let state_param = random_url_safe(16);

    let auth_url = format!(
        "{server_url}/oauth/authorize?response_type=code\
         &client_id={cid}\
         &redirect_uri={ru}\
         &scope={sc}\
         &state={st}\
         &code_challenge={ch}\
         &code_challenge_method=S256",
        cid = urlencoding::encode(&client_id),
        ru = urlencoding::encode(&redirect_uri),
        sc = urlencoding::encode(scope),
        st = urlencoding::encode(&state_param),
        ch = urlencoding::encode(&challenge),
    );

    eprintln!("Opening browser for authorization...");
    eprintln!("{auth_url}");
    webbrowser::open(&auth_url).ok();

    let code = wait_for_callback(listener, &state_param)?;

    let resp: TokenResponse = reqwest::Client::new()
        .post(format!("{server_url}/oauth/token"))
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", redirect_uri.as_str()),
            ("client_id", client_id.as_str()),
            ("code_verifier", verifier.as_str()),
        ])
        .send()
        .await
        .context("token request")?
        .error_for_status()
        .context("token response")?
        .json()
        .await
        .context("parse token response")?;

    let tokens = StoredTokens {
        access_token: resp.access_token,
        refresh_token: resp.refresh_token,
        expires_at: Utc::now() + Duration::seconds(resp.expires_in),
        scope: resp.scope,
        client_id,
        server_url: server_url.to_string(),
    };

    // Cache the client_id for next time.
    let cached = CachedClient {
        client_id: tokens.client_id.clone(),
        server_url: server_url.to_string(),
    };
    let cache_path = client_cache_path();
    if let Some(parent) = cache_path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    std::fs::write(&cache_path, serde_json::to_string(&cached)?).ok();

    Ok(tokens)
}

/// Return a fresh access token, refreshing if needed.
#[allow(dead_code)]
pub async fn ensure_fresh(server_url: &str) -> Result<String> {
    let mut tokens = load_tokens()?;

    // If still valid with 30s margin, return as-is.
    if tokens.expires_at > Utc::now() + Duration::seconds(30) {
        return Ok(tokens.access_token);
    }

    // Refresh.
    let resp: TokenResponse = reqwest::Client::new()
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

    tokens.access_token = resp.access_token.clone();
    tokens.refresh_token = resp.refresh_token;
    tokens.expires_at = Utc::now() + Duration::seconds(resp.expires_in);
    save_tokens(&tokens)?;

    Ok(resp.access_token)
}
