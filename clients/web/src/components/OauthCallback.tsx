/**
 * Handles the OAuth authorization code callback at /oauth/callback.
 *
 * Exchanges the `code` + PKCE verifier for tokens, persists them, and
 * redirects the user to the app root.
 */

import { useEffect, useState } from "preact/hooks";
import { completeLogin } from "../auth/oauth";
import { saveTokens } from "../auth/tokens";
import { oauthCfg } from "../api";

export function OauthCallback() {
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    completeLogin(oauthCfg)
      .then((tokens) => {
        saveTokens(tokens);
        // Replace history entry so the callback URL isn't in the back stack.
        window.history.replaceState({}, "", "/");
        location.hash = "#/";
      })
      .catch((e: unknown) => {
        setError(e instanceof Error ? e.message : String(e));
      });
  }, []);

  if (error) {
    return (
      <div class="register-shell">
        <div class="register-card">
          <h2 style={{ color: "var(--danger)", marginBottom: "0.75rem" }}>Erreur de connexion</h2>
          <p style={{ fontSize: "0.85rem", color: "var(--text-muted)", marginBottom: "1rem" }}>
            {error}
          </p>
          <button class="btn-primary" onClick={() => { location.hash = "#/login"; }}>
            Réessayer
          </button>
        </div>
      </div>
    );
  }

  return (
    <div class="register-shell">
      <div class="register-card">
        <p style={{ color: "var(--text-muted)" }}>Connexion en cours…</p>
      </div>
    </div>
  );
}
