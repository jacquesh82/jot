/**
 * OAuth 2.1 + PKCE client for the jot web SPA.
 *
 * DCR:  POST /oauth/register → caches client_id in localStorage.
 * Auth: beginLogin() → redirect to /oauth/authorize.
 *       completeLogin() → exchange code for tokens at /oauth/token.
 */

import { challengeFromVerifier, randomVerifier } from "./pkce";

export interface OauthConfig {
  serverUrl: string;
  scope: string;
}

export interface TokenSet {
  access_token: string;
  token_type: string;
  expires_in: number;
  refresh_token: string;
  scope: string;
}

/** Ensure a client_id is registered via DCR. Cached in localStorage. */
export async function ensureClient(cfg: OauthConfig): Promise<string> {
  const cached = localStorage.getItem("jot.oauth.client_id");
  if (cached) return cached;
  const resp = await fetch(`${cfg.serverUrl}/oauth/register`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      client_name: "jot web",
      redirect_uris: [`${window.location.origin}/oauth/callback`],
      token_endpoint_auth_method: "none",
    }),
  });
  if (!resp.ok) throw new Error(`DCR failed: ${resp.status}`);
  const json = await resp.json() as { client_id: string };
  localStorage.setItem("jot.oauth.client_id", json.client_id);
  return json.client_id;
}

/**
 * Create a brand-new identity on the server and immediately receive an OAuth
 * access + refresh token bound to this SPA's DCR client_id. Replaces the
 * legacy `POST /register` → device-JWT path. Throws on 403 (invite required
 * or registration closed) with the server's reason in the message.
 */
export async function signup(
  cfg: OauthConfig,
  inviteToken?: string,
): Promise<TokenSet> {
  const clientId = await ensureClient(cfg);
  const body: Record<string, string> = { client_id: clientId, scope: cfg.scope };
  if (inviteToken) body.invite_token = inviteToken;
  const resp = await fetch(`${cfg.serverUrl}/oauth/signup`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });
  if (!resp.ok) {
    const { error: reason } = await resp.json().catch(() => ({ error: "unknown" }));
    const err = new Error(reason ?? `signup failed: ${resp.status}`);
    (err as Error & { status?: number; reason?: string }).status = resp.status;
    (err as Error & { status?: number; reason?: string }).reason = reason;
    throw err;
  }
  return resp.json() as Promise<TokenSet>;
}

/**
 * Start the OAuth login flow: generate PKCE verifier + state, store them in
 * sessionStorage, then redirect the browser to the authorization endpoint.
 */
export async function beginLogin(cfg: OauthConfig): Promise<void> {
  const clientId = await ensureClient(cfg);
  const verifier = randomVerifier();
  const challenge = await challengeFromVerifier(verifier);
  const state = randomVerifier(16);
  sessionStorage.setItem("jot.oauth.verifier", verifier);
  sessionStorage.setItem("jot.oauth.state", state);
  const params = new URLSearchParams({
    response_type: "code",
    client_id: clientId,
    redirect_uri: `${window.location.origin}/oauth/callback`,
    scope: cfg.scope,
    state,
    code_challenge: challenge,
    code_challenge_method: "S256",
  });
  window.location.href = `${cfg.serverUrl}/oauth/authorize?${params}`;
}

/**
 * Complete the OAuth flow after the browser returns to /oauth/callback.
 * Validates the `state` parameter, exchanges the code for tokens.
 */
export async function completeLogin(cfg: OauthConfig): Promise<TokenSet> {
  const url = new URL(window.location.href);
  const code = url.searchParams.get("code");
  const state = url.searchParams.get("state");
  if (!code || state !== sessionStorage.getItem("jot.oauth.state")) {
    throw new Error("invalid callback: missing code or state mismatch");
  }
  const verifier = sessionStorage.getItem("jot.oauth.verifier");
  if (!verifier) throw new Error("missing PKCE verifier in sessionStorage");
  sessionStorage.removeItem("jot.oauth.verifier");
  sessionStorage.removeItem("jot.oauth.state");
  const clientId = await ensureClient(cfg);
  const resp = await fetch(`${cfg.serverUrl}/oauth/token`, {
    method: "POST",
    headers: { "Content-Type": "application/x-www-form-urlencoded" },
    body: new URLSearchParams({
      grant_type: "authorization_code",
      code,
      redirect_uri: `${window.location.origin}/oauth/callback`,
      client_id: clientId,
      code_verifier: verifier,
    }),
  });
  if (!resp.ok) throw new Error(`token exchange failed: ${resp.status}`);
  return resp.json() as Promise<TokenSet>;
}
