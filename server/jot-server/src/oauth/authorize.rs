//! `GET /oauth/authorize` — show consent page.
//! `POST /oauth/authorize` — process consent decision.
use super::session::SessionUser;
use api::{ApiError, AppState};
use axum::{
    extract::{Form, Query, State},
    response::{Html, Redirect},
};
use chrono::{Duration, Utc};
use serde::Deserialize;
use storage::oauth::{find_client, save_auth_code, StoredAuthCode};

#[derive(Debug, Deserialize)]
pub struct AuthorizeQuery {
    pub response_type: String,
    pub client_id: String,
    pub redirect_uri: String,
    pub scope: Option<String>,
    pub state: Option<String>,
    pub code_challenge: String,
    pub code_challenge_method: String,
}

#[derive(Debug, Deserialize)]
pub struct ConsentDecision {
    pub action: String,
    pub client_id: String,
    pub redirect_uri: String,
    pub scope: String,
    pub code_challenge: String,
    pub state: Option<String>,
}

pub async fn get(
    State(state): State<AppState>,
    Query(q): Query<AuthorizeQuery>,
    user: SessionUser,
) -> Result<Html<String>, ApiError> {
    if q.response_type != "code" {
        return Err(ApiError::BadRequest("response_type must be 'code'".into()));
    }
    if q.code_challenge_method != "S256" {
        return Err(ApiError::BadRequest(
            "code_challenge_method must be 'S256'".into(),
        ));
    }

    let client = find_client(&state.db, &q.client_id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .ok_or_else(|| ApiError::BadRequest("unknown client_id".into()))?;

    if !client.redirect_uris.contains(&q.redirect_uri) {
        return Err(ApiError::BadRequest("redirect_uri not registered".into()));
    }

    let scope = q.scope.clone().unwrap_or_else(|| client.scope.clone());
    let scope_list: Vec<&str> = scope.split_whitespace().collect();
    let state_val = q.state.clone().unwrap_or_default();

    let html = format!(
        r#"<!doctype html>
<html>
<head><title>Authorize {cn}</title></head>
<body>
<h1>Authorize {cn}</h1>
<p><strong>{cn}</strong> is requesting access to your jot account.</p>
<p>Requested permissions:</p>
<ul>{scopes}</ul>
<p>Identity: {iid}</p>
<form method="post" action="/oauth/authorize">
  <input type="hidden" name="client_id"     value="{cid}"/>
  <input type="hidden" name="redirect_uri"  value="{ru}"/>
  <input type="hidden" name="scope"         value="{scope}"/>
  <input type="hidden" name="code_challenge" value="{cc}"/>
  <input type="hidden" name="state"         value="{st}"/>
  <button type="submit" name="action" value="approve">Approve</button>
  <button type="submit" name="action" value="deny">Deny</button>
</form>
</body></html>"#,
        cn = html_escape(&client.client_name),
        scopes = scope_list
            .iter()
            .map(|s| format!("<li>{}</li>", html_escape(s)))
            .collect::<String>(),
        iid = user.0.identity_id,
        cid = html_escape(&q.client_id),
        ru = html_escape(&q.redirect_uri),
        scope = html_escape(&scope),
        cc = html_escape(&q.code_challenge),
        st = html_escape(&state_val),
    );

    Ok(Html(html))
}

pub async fn post(
    State(state): State<AppState>,
    user: SessionUser,
    Form(decision): Form<ConsentDecision>,
) -> Result<Redirect, ApiError> {
    if decision.action != "approve" {
        let mut url = url::Url::parse(&decision.redirect_uri)
            .map_err(|e| ApiError::BadRequest(e.to_string()))?;
        url.query_pairs_mut().append_pair("error", "access_denied");
        if let Some(s) = &decision.state {
            url.query_pairs_mut().append_pair("state", s);
        }
        return Ok(Redirect::to(url.as_str()));
    }

    let code = auth::codes::generate();
    let stored = StoredAuthCode {
        code: code.clone(),
        client_id: decision.client_id.clone(),
        identity_id: user.0.identity_id,
        device_id: user.0.device_id,
        redirect_uri: decision.redirect_uri.clone(),
        scope: decision.scope.clone(),
        code_challenge: decision.code_challenge.clone(),
        expires_at: Utc::now() + Duration::seconds(60),
        consumed: false,
    };

    save_auth_code(&state.db, &stored)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    let mut url =
        url::Url::parse(&decision.redirect_uri).map_err(|e| ApiError::BadRequest(e.to_string()))?;
    url.query_pairs_mut().append_pair("code", &code);
    if let Some(s) = &decision.state {
        if !s.is_empty() {
            url.query_pairs_mut().append_pair("state", s);
        }
    }

    Ok(Redirect::to(url.as_str()))
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}
