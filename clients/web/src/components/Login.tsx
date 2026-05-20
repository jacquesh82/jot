/**
 * Primary login screen using OAuth Auth Code + PKCE.
 *
 * The legacy DeviceRegister flow (4-digit code / token paste) is preserved
 * as a secondary path for self-hosted instances without OAuth, or for CLI
 * users who want to pair via the link command.
 */

import { BookOpen, LogIn } from "lucide-react";
import { beginLogin } from "../auth/oauth";
import { DeviceRegister } from "./DeviceRegister";
import { oauthCfg } from "../api";
import { useState } from "preact/hooks";

export function Login() {
  const [showLegacy, setShowLegacy] = useState(false);

  if (showLegacy) {
    return (
      <div>
        <DeviceRegister />
        <div style={{ textAlign: "center", marginTop: "1rem" }}>
          <button
            style={{ fontSize: "0.8rem", color: "var(--text-muted)" }}
            onClick={() => setShowLegacy(false)}
          >
            ← Retour à la connexion OAuth
          </button>
        </div>
      </div>
    );
  }

  return (
    <div class="register-shell">
      <div class="register-card">
        <div style={{ display: "flex", alignItems: "center", gap: "0.5rem", marginBottom: "1.5rem" }}>
          <BookOpen size={20} />
          <strong style={{ fontSize: "1.1rem" }}>jot</strong>
        </div>

        <h2 style={{ marginBottom: "0.5rem" }}>Connexion</h2>
        <p style={{ fontSize: "0.85rem", color: "var(--text-muted)", marginBottom: "1.5rem" }}>
          Connectez-vous à votre instance jot via OAuth 2.1.
        </p>

        <button
          class="btn-primary"
          style={{ justifyContent: "center", padding: "0.65rem", width: "100%" }}
          onClick={() => beginLogin(oauthCfg)}
        >
          <LogIn size={15} /> Se connecter à jot
        </button>

        <div style={{ marginTop: "1.5rem", textAlign: "center" }}>
          <button
            style={{ fontSize: "0.78rem", color: "var(--text-muted)" }}
            onClick={() => setShowLegacy(true)}
          >
            Utiliser la connexion legacy (code de jumelage / invite)
          </button>
        </div>
      </div>
    </div>
  );
}
