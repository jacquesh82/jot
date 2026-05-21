//! `jot-server` — the jot HTTP + MCP server binary.
//!
//! Subcommands:
//!   serve     — run the axum HTTP server (routes from server/api) and the MCP
//!               endpoint at /mcp (Streamable HTTP, backed by server/mcp-core).
//!   openapi   — dump the OpenAPI spec to stdout (same as the gen-openapi binary).

mod mcp;
mod oauth;
mod ops;

use anyhow::Result;
use api::{
    auth::{make_claims, sign_token},
    AppState,
};
use clap::Parser;
use ed25519_dalek::pkcs8::{spki::EncodePublicKey, DecodePrivateKey, EncodePrivateKey};
use jot_core::crypto::signing::generate_device_keypair;
use std::{net::SocketAddr, sync::Arc};
use storage::{Db, LocalStore};
use uuid::Uuid;

#[derive(Parser)]
#[command(name = "jot-server", version)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(clap::Subcommand)]
enum Cmd {
    /// Run the HTTP + MCP server.
    Serve(ServeArgs),
    /// Dump the OpenAPI spec to stdout.
    Openapi,
}

#[derive(clap::Args)]
struct ServeArgs {
    /// Address to bind (host:port).
    #[arg(long, default_value = "0.0.0.0:3000")]
    bind: String,
    /// Explicit path to the SQLite database file.
    #[arg(long)]
    db: Option<String>,
    /// Explicit path to the blobs directory.
    #[arg(long)]
    blobs: Option<String>,
    /// Allow anyone to create an account without an invite token.
    #[arg(long)]
    open_registration: bool,
    /// Port shorthand (overrides --bind port). Kept for compatibility with old jot serve --port.
    #[arg(long)]
    port: Option<u16>,
    /// Public base URL of this server (used in OAuth metadata). Defaults to http://<bind>.
    #[arg(long)]
    public_url: Option<String>,
    /// Accept legacy device JWTs in addition to OAuth access tokens.
    ///
    /// Phase C5 migration flag: set this while clients are being migrated to
    /// OAuth. A warning is logged for every legacy token used. Once warnings
    /// stop, remove this flag (and eventually the device-JWT code path).
    ///
    /// Default: off. New deployments should NOT set this flag.
    #[arg(long)]
    legacy_device_tokens: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Serve(args) => serve(args).await,
        Cmd::Openapi => openapi(),
    }
}

async fn serve(mut args: ServeArgs) -> Result<()> {
    // --port flag overrides the port part of --bind (backward compat)
    if let Some(port) = args.port {
        let host = args.bind.split(':').next().unwrap_or("0.0.0.0");
        args.bind = format!("{host}:{port}");
    }

    let data_dir = dirs::data_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("jot");
    std::fs::create_dir_all(&data_dir)?;

    let db_path = args
        .db
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| data_dir.join("jot.db"));
    let blobs_path = args
        .blobs
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| data_dir.join("blobs"));
    std::fs::create_dir_all(&blobs_path)?;

    let db_url = format!("sqlite://{}", db_path.display());
    let db = Db::connect(&db_url).await?;
    let (before, after) = db.migrate_with_version().await?;
    if after > before {
        tracing::info!(from = before, to = after, "migrations applied");
    } else {
        tracing::info!(version = after, "schema up to date");
    }
    let schema_version = after;

    let key_path = data_dir.join("server_key.pem");
    let (signing_pem, verifying_pem) = load_or_generate_keypair(&key_path)?;

    let (identity_secret, identity_public) = load_or_generate_identity(&data_dir)?;
    let identity_privkey = identity_secret;

    // OAuth signing key — separate from device-JWT key.
    let oauth_key_path = data_dir.join("oauth_signing_key.pem");
    let oauth_signing_pem = load_or_generate_keypair(&oauth_key_path)?.0;

    let public_url = args
        .public_url
        .unwrap_or_else(|| format!("http://{}", args.bind.replace("0.0.0.0", "127.0.0.1")));

    let oauth_issuer = auth::jwt::JwtIssuer::new(
        oauth_signing_pem.as_bytes(),
        public_url.clone(),
        public_url.clone(),
    )?;

    if args.legacy_device_tokens {
        tracing::warn!(
            "legacy device JWT acceptance is ENABLED via --legacy-device-tokens; \
             monitor logs for deprecation warnings and remove this flag once \
             all clients have migrated to OAuth"
        );
    }

    let blobs = Arc::new(LocalStore::new(&blobs_path));
    let state = AppState::new(
        db,
        blobs.clone(),
        signing_pem.clone(),
        verifying_pem,
        identity_privkey,
    )
    .with_open_registration(args.open_registration)
    .with_schema_version(schema_version)
    .with_oauth_jwt(oauth_issuer)
    .with_public_url(public_url)
    .with_legacy_device_tokens(args.legacy_device_tokens);

    // Auto-register a local device + identity if none stored yet
    maybe_bootstrap_local_device(&data_dir, &state, &identity_public).await?;

    // Build the main router (api routes at bare paths — no /api/v1 prefix)
    let ops = Arc::new(ops::StorageOps {
        db: state.db.clone(),
        blobs: blobs.clone(),
    });
    let mcp_service = mcp::build_service(ops, state.clone());

    let app = api::build_routes()
        .nest_service("/mcp", mcp_service)
        .route(
            "/.well-known/oauth-authorization-server",
            axum::routing::get(oauth::metadata::authorization_server),
        )
        .route(
            "/.well-known/oauth-protected-resource",
            axum::routing::get(oauth::metadata::protected_resource),
        )
        .route(
            "/oauth/register",
            axum::routing::post(oauth::register::handler),
        )
        .route(
            "/oauth/authorize",
            axum::routing::get(oauth::authorize::get).post(oauth::authorize::post),
        )
        .route("/oauth/token", axum::routing::post(oauth::token::handler))
        .route("/oauth/signup", axum::routing::post(oauth::signup::handler))
        .route("/oauth/revoke", axum::routing::post(oauth::revoke::handler))
        .route("/login", axum::routing::post(oauth::session::login))
        .with_state(state);

    let addr: SocketAddr = args.bind.parse()?;
    tracing::info!(addr = %addr, "jot-server listening");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

fn openapi() -> Result<()> {
    use utoipa::OpenApi as _;
    let json = api::ApiDoc::openapi().to_pretty_json()?;
    println!("{json}");
    Ok(())
}

fn load_or_generate_keypair(key_path: &std::path::Path) -> Result<(String, String)> {
    if key_path.exists() {
        let pem = std::fs::read_to_string(key_path)?;
        let signing_key = ed25519_dalek::SigningKey::from_pkcs8_pem(&pem)?;
        let v_pem = signing_key
            .verifying_key()
            .to_public_key_pem(Default::default())?;
        return Ok((pem, v_pem));
    }
    let (signing_key, _) = generate_device_keypair();
    let s_pem = signing_key.to_pkcs8_pem(Default::default())?.to_string();
    let v_pem = signing_key
        .verifying_key()
        .to_public_key_pem(Default::default())?;
    std::fs::write(key_path, &s_pem)?;
    Ok((s_pem, v_pem))
}

fn load_or_generate_identity(
    data_dir: &std::path::Path,
) -> Result<([u8; 32], x25519_dalek::PublicKey)> {
    use x25519_dalek::{PublicKey, StaticSecret};
    let key_path = data_dir.join("identity.key");
    if key_path.exists() {
        let bytes = std::fs::read(&key_path)?;
        anyhow::ensure!(bytes.len() == 32, "identity key file is corrupt");
        let mut raw = [0u8; 32];
        raw.copy_from_slice(&bytes);
        let secret = StaticSecret::from(raw);
        let public = PublicKey::from(&secret);
        return Ok((raw, public));
    }
    use jot_core::crypto::generate_static_keypair;
    let (secret, public) = generate_static_keypair();
    let raw = secret.to_bytes();
    std::fs::write(&key_path, raw)?;
    Ok((raw, public))
}

/// Bootstrap a local device+identity on first run. Uses a sentinel file to
/// detect whether bootstrap has already run, matching the pattern from
/// `clients/jot-cli/src/commands/serve.rs`.
async fn maybe_bootstrap_local_device(
    data_dir: &std::path::Path,
    state: &AppState,
    identity_public: &x25519_dalek::PublicKey,
) -> Result<()> {
    let sentinel = data_dir.join(".bootstrapped");
    if sentinel.exists() {
        return Ok(());
    }

    let device_id = Uuid::new_v4();
    let identity_id = Uuid::new_v4();
    let (_, dev_verifying) = generate_device_keypair();
    let dev_pub_ed = hex::encode(dev_verifying.to_bytes());
    let dev_pub_x = "00".repeat(32);

    let device = jot_core::models::Device {
        id: device_id,
        identity_id,
        pub_key_x25519: dev_pub_x,
        pub_key_ed25519: dev_pub_ed,
        name: hostname(),
        last_seen: chrono::Utc::now(),
    };
    state.db.insert_device(&device).await?;

    let claims = make_claims(&device_id.to_string(), &identity_id.to_string());
    let token = sign_token(&claims, &state.signing_key_pem)?;

    let friendly_name = format!("user-{}", &identity_id.to_string()[..8]);
    state
        .db
        .insert_identity(&identity_id.to_string(), &friendly_name)
        .await?;

    state
        .db
        .set_identity_pubkey(&identity_id.to_string(), identity_public.as_bytes())
        .await?;

    let default_board = jot_core::models::Board {
        id: Uuid::new_v4(),
        identity_id,
        name: "Notes".to_string(),
        position: 0,
        created_at: chrono::Utc::now(),
    };
    state.db.insert_board(&default_board).await?;

    // Write sentinel so we don't repeat bootstrap on next start
    std::fs::write(&sentinel, "")?;

    tracing::info!(
        identity_id = %identity_id,
        token = %token,
        "bootstrap: local device registered"
    );
    Ok(())
}

fn hostname() -> String {
    std::env::var("HOSTNAME")
        .or_else(|_| std::fs::read_to_string("/etc/hostname").map(|s| s.trim().to_string()))
        .unwrap_or_else(|_| "jot-server".to_string())
}
