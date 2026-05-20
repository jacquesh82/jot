//! RFC 7591 Dynamic Client Registration logic (pure, no I/O).
//!
//! Only public clients (PKCE, no client_secret) are supported in Phase C4.
//! Confidential clients are accepted for storage but the token endpoint
//! rejects them at exchange time (out of Phase C4 scope).

use crate::scopes;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use storage::oauth::{ClientType, OauthClient};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub client_name: String,
    pub redirect_uris: Vec<String>,
    #[serde(default)]
    pub grant_types: Vec<String>,
    #[serde(default)]
    pub response_types: Vec<String>,
    #[serde(default)]
    pub token_endpoint_auth_method: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RegisterResponse {
    pub client_id: String,
    /// Only set for confidential clients (out of C4 scope).
    pub client_secret: Option<String>,
    pub client_id_issued_at: i64,
    /// 0 = never expires.
    pub client_secret_expires_at: i64,
    pub grant_types: Vec<String>,
    pub response_types: Vec<String>,
    pub redirect_uris: Vec<String>,
    pub token_endpoint_auth_method: String,
    pub scope: String,
}

#[derive(Debug)]
pub struct RegisterOutcome {
    pub stored: OauthClient,
    pub response: RegisterResponse,
}

/// Validate and build a new client registration. Persisting to DB is the
/// caller's responsibility.
pub fn register(req: RegisterRequest) -> Result<RegisterOutcome> {
    if req.redirect_uris.is_empty() {
        anyhow::bail!("redirect_uris cannot be empty");
    }
    for u in &req.redirect_uris {
        validate_redirect_uri(u)?;
    }

    let auth_method = req
        .token_endpoint_auth_method
        .unwrap_or_else(|| "none".into());

    // Phase C4: reject confidential-client registrations.
    if auth_method != "none" {
        anyhow::bail!(
            "only public clients (token_endpoint_auth_method=none) are supported"
        );
    }

    let client_id = Uuid::new_v4().to_string();
    let scope = req.scope.unwrap_or_else(default_scope);
    let grant_types = if req.grant_types.is_empty() {
        vec!["authorization_code".into(), "refresh_token".into()]
    } else {
        req.grant_types
    };
    let response_types = if req.response_types.is_empty() {
        vec!["code".into()]
    } else {
        req.response_types
    };

    let stored = OauthClient {
        client_id: client_id.clone(),
        client_secret_hash: None,
        client_type: ClientType::Public,
        client_name: req.client_name,
        redirect_uris: req.redirect_uris.clone(),
        grant_types: grant_types.clone(),
        response_types: response_types.clone(),
        scope: scope.clone(),
        token_endpoint_auth_method: auth_method.clone(),
    };

    let response = RegisterResponse {
        client_id,
        client_secret: None,
        client_id_issued_at: chrono::Utc::now().timestamp(),
        client_secret_expires_at: 0,
        grant_types,
        response_types,
        redirect_uris: req.redirect_uris,
        token_endpoint_auth_method: auth_method,
        scope,
    };

    Ok(RegisterOutcome { stored, response })
}

fn validate_redirect_uri(u: &str) -> Result<()> {
    let parsed = url::Url::parse(u)?;
    let scheme = parsed.scheme();
    let is_loopback = matches!(
        parsed.host_str(),
        Some("127.0.0.1") | Some("::1") | Some("localhost")
    );
    let is_https = scheme == "https";
    let is_http_loopback = scheme == "http" && is_loopback;
    let is_custom = scheme != "http" && scheme != "https";
    if !(is_https || is_http_loopback || is_custom) {
        anyhow::bail!(
            "redirect_uri must be https, http loopback, or a custom scheme: {u}"
        );
    }
    Ok(())
}

fn default_scope() -> String {
    [
        scopes::NOTES_READ,
        scopes::NOTES_WRITE,
        scopes::BOARDS_READ,
        scopes::BOARDS_WRITE,
        scopes::JOURNAL_READ,
        scopes::JOURNAL_WRITE,
        scopes::AUDIO_READ,
        scopes::AUDIO_WRITE,
        scopes::LINK_MANAGE,
    ]
    .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loopback_req(name: &str) -> RegisterRequest {
        RegisterRequest {
            client_name: name.into(),
            redirect_uris: vec!["http://127.0.0.1:42424/callback".into()],
            grant_types: vec![],
            response_types: vec![],
            token_endpoint_auth_method: None,
            scope: None,
        }
    }

    #[test]
    fn public_client_registers_no_secret() {
        let out = register(loopback_req("Claude Desktop")).unwrap();
        assert!(out.response.client_secret.is_none());
        assert_eq!(out.stored.client_type, ClientType::Public);
    }

    #[test]
    fn rejects_plain_http_remote() {
        let req = RegisterRequest {
            client_name: "x".into(),
            redirect_uris: vec!["http://evil.example/cb".into()],
            grant_types: vec![],
            response_types: vec![],
            token_endpoint_auth_method: None,
            scope: None,
        };
        let err = register(req).unwrap_err();
        assert!(err.to_string().contains("redirect_uri"), "{err}");
    }

    #[test]
    fn rejects_empty_redirect_uris() {
        let req = RegisterRequest {
            client_name: "y".into(),
            redirect_uris: vec![],
            grant_types: vec![],
            response_types: vec![],
            token_endpoint_auth_method: None,
            scope: None,
        };
        assert!(register(req).is_err());
    }

    #[test]
    fn custom_scheme_allowed() {
        let req = RegisterRequest {
            client_name: "z".into(),
            redirect_uris: vec!["myapp://callback".into()],
            grant_types: vec![],
            response_types: vec![],
            token_endpoint_auth_method: None,
            scope: None,
        };
        assert!(register(req).is_ok());
    }

    #[test]
    fn https_allowed() {
        let req = RegisterRequest {
            client_name: "w".into(),
            redirect_uris: vec!["https://app.example.com/cb".into()],
            grant_types: vec![],
            response_types: vec![],
            token_endpoint_auth_method: None,
            scope: None,
        };
        assert!(register(req).is_ok());
    }
}
