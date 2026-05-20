//! `/.well-known` OAuth metadata endpoints per RFC 8414 and MCP Auth spec.
use api::AppState;
use axum::{extract::State, Json};
use serde_json::{json, Value};

pub async fn authorization_server(State(state): State<AppState>) -> Json<Value> {
    let base = &state.public_url;
    Json(json!({
        "issuer": base,
        "authorization_endpoint": format!("{base}/oauth/authorize"),
        "token_endpoint": format!("{base}/oauth/token"),
        "revocation_endpoint": format!("{base}/oauth/revoke"),
        "registration_endpoint": format!("{base}/oauth/register"),
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none"],
        "scopes_supported": [
            "notes:read", "notes:write",
            "boards:read", "boards:write",
            "tasks:read",  "tasks:write",
            "journal:read","journal:write",
            "audio:read",  "audio:write",
            "link:manage", "identity:manage",
            "mcp:*"
        ]
    }))
}

pub async fn protected_resource(State(state): State<AppState>) -> Json<Value> {
    let base = &state.public_url;
    Json(json!({
        "resource": base,
        "authorization_servers": [base],
        "scopes_supported": ["mcp:*"],
        "bearer_methods_supported": ["header"]
    }))
}
