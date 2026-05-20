/**
 * Token persistence and auto-refresh for the jot web SPA.
 *
 * Storage strategy (v1 — trade-off documented):
 *   - access_token: sessionStorage (cleared on tab close).
 *   - refresh_token: localStorage (survives tab close, plain JSON).
 *
 * NOTE: Refresh token is stored unencrypted in localStorage. This is a known
 * trade-off for v1: OS-level encryption applies on most devices, and
 * encrypting under a per-device IndexedDB key adds complexity without
 * meaningful security gain for the typical jot self-hosted deployment.
 * Upgrade path: derive a key from a device secret in IndexedDB and wrap the
 * refresh token before writing to localStorage.
 */

import { ensureClient, OauthConfig, TokenSet } from "./oauth";

export interface StoredTokens extends TokenSet {
  expires_at: number;
}

const SESSION_KEY = "jot.oauth.tokens";
const REFRESH_KEY = "jot.oauth.refresh";

export function loadTokens(): StoredTokens | null {
  const raw = sessionStorage.getItem(SESSION_KEY);
  if (raw) {
    try { return JSON.parse(raw) as StoredTokens; } catch { /* corrupt */ }
  }
  // Reconstruct a minimal StoredTokens from the persisted refresh entry so
  // ensureFresh() can attempt a token refresh on the next page load.
  const persisted = localStorage.getItem(REFRESH_KEY);
  if (persisted) {
    try {
      const p = JSON.parse(persisted) as { refresh_token: string; expires_at: number };
      // access_token is empty — ensureFresh will detect expiry and refresh.
      return {
        access_token: "",
        token_type: "Bearer",
        expires_in: 0,
        expires_at: p.expires_at,
        refresh_token: p.refresh_token,
        scope: "",
      };
    } catch { /* corrupt */ }
  }
  return null;
}

export function saveTokens(t: TokenSet): StoredTokens {
  const stored: StoredTokens = {
    ...t,
    expires_at: Date.now() + t.expires_in * 1000,
  };
  sessionStorage.setItem(SESSION_KEY, JSON.stringify(stored));
  localStorage.setItem(
    REFRESH_KEY,
    JSON.stringify({ refresh_token: t.refresh_token, expires_at: stored.expires_at }),
  );
  return stored;
}

export function clearTokens(): void {
  sessionStorage.removeItem(SESSION_KEY);
  localStorage.removeItem(REFRESH_KEY);
  localStorage.removeItem("jot.oauth.client_id");
}

/** Returns a fresh access token, refreshing if needed (within 30 s of expiry). */
export async function ensureFresh(cfg: OauthConfig): Promise<string> {
  const stored = loadTokens();
  if (!stored) throw new Error("not logged in");
  if (stored.expires_at > Date.now() + 30_000 && stored.access_token) {
    return stored.access_token;
  }
  if (!stored.refresh_token) throw new Error("no refresh token available");
  const clientId = await ensureClient(cfg);
  const resp = await fetch(`${cfg.serverUrl}/oauth/token`, {
    method: "POST",
    headers: { "Content-Type": "application/x-www-form-urlencoded" },
    body: new URLSearchParams({
      grant_type: "refresh_token",
      refresh_token: stored.refresh_token,
      client_id: clientId,
    }),
  });
  if (!resp.ok) {
    clearTokens();
    throw new Error(`token refresh failed: ${resp.status}`);
  }
  const fresh = await resp.json() as TokenSet;
  return saveTokens(fresh).access_token;
}
