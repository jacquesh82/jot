import { useEffect, useRef, useState } from "preact/hooks";
import { BookOpen, RefreshCw, Link, Hash } from "lucide-react";
import { getLinkByCode, getLinkStatus, registerPubkey } from "../api";
import { QrCode } from "./QrCode";
import { t } from "../i18n";

const BASE = "";

type Mode =
  | "choice"
  | "loading"
  | "invite_required"
  | "registration_closed"
  | "link"
  | "join_by_code"
  | "done";

// Read invite token from URL hash: #/register?invite=<token>
function readHashInvite(): string | null {
  const h = location.hash.replace(/^#\/?register\??/, "");
  const m = h.match(/(?:^|&)invite=([^&]+)/);
  return m ? m[1] : null;
}

export function DeviceRegister() {
  const hashInvite = readHashInvite();
  // If URL carries an invite token, skip the choice screen and attempt register immediately
  const [mode, setMode] = useState<Mode>(hashInvite ? "loading" : "choice");
  const [inviteInput, setInviteInput] = useState("");
  const [inviteError, setInviteError] = useState<string | null>(null);
  const [linkToken, setLinkToken] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [codeInput, setCodeInput] = useState("");
  const [codeStatus, setCodeStatus] = useState<string | null>(null);
  const pollRef = useRef<ReturnType<typeof setInterval> | null>(null);

  useEffect(() => {
    if (hashInvite) attemptRegister(hashInvite);
    return () => { if (pollRef.current) clearInterval(pollRef.current); };
  }, []);

  async function attemptRegister(invite?: string) {
    setInviteError(null);
    try {
      const body: Record<string, string> = {};
      if (invite) body.invite_token = invite;

      const r = await fetch(`${BASE}/register`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(body),
      });

      if (r.ok) {
        const { jwt } = await r.json();
        localStorage.setItem("token", jwt);
        await registerPubkey();
        location.hash = "#/";
        return;
      }

      const { error: reason } = await r.json().catch(() => ({ error: "unknown" }));

      if (r.status === 403) {
        if (reason === "invite_required") {
          setMode(invite ? "invite_required" : "invite_required");
          if (invite) setInviteError("Invite token invalide ou révoqué.");
        } else {
          setMode("registration_closed");
        }
      } else {
        setError(`Erreur: ${reason}`);
        setMode("invite_required");
      }
    } catch (e) {
      setError(String(e));
      setMode("invite_required");
    }
  }

  async function initLink() {
    setError(null);
    try {
      const r = await fetch(`${BASE}/link/init`, { method: "POST" });
      if (!r.ok) throw new Error(await r.text());
      const { token } = await r.json();
      setLinkToken(token);
      setMode("link");
      pollRef.current = setInterval(async () => {
        try {
          const s = await getLinkStatus(token);
          if (s.status === "confirmed" && s.jwt) {
            clearInterval(pollRef.current!);
            localStorage.setItem("token", s.jwt);
            await registerPubkey();
            location.hash = "#/";
          }
        } catch {}
      }, 2000);
    } catch (e) {
      setError(String(e));
    }
  }

  async function tryCode(code: string) {
    const clean = code.replace(/\D/g, "").slice(0, 4);
    if (clean.length !== 4) {
      setCodeStatus("Code à 4 chiffres requis");
      return;
    }
    setCodeStatus("Recherche…");
    if (pollRef.current) clearInterval(pollRef.current);
    const fetchOnce = async () => {
      try {
        const r = await getLinkByCode(clean);
        if (r.status === "confirmed" && r.jwt) {
          if (pollRef.current) clearInterval(pollRef.current);
          localStorage.setItem("token", r.jwt);
          // registerPubkey utilise crypto.subtle qui n'existe pas en HTTP
          // hors localhost. On essaie sans bloquer le link en cas d'échec —
          // l'utilisateur pourra retenter depuis Profil quand le serveur
          // sera en HTTPS (le sharing nécessite la pubkey publiée).
          try {
            if (!window.isSecureContext || !window.crypto?.subtle) {
              throw new Error("insecure_context");
            }
            await registerPubkey();
          } catch (e) {
            console.warn("registerPubkey skipped:", e);
          }
          location.hash = "#/";
          return;
        }
        if (r.status === "expired") {
          if (pollRef.current) clearInterval(pollRef.current);
          setCodeStatus("Session expirée — régénère le code sur l'autre appareil");
          return;
        }
        setCodeStatus("En attente de confirmation…");
      } catch (e) {
        if (pollRef.current) clearInterval(pollRef.current);
        setCodeStatus(
          String(e).includes("not_found")
            ? "Aucune session active pour ce code"
            : `Erreur : ${e}`,
        );
      }
    };
    await fetchOnce();
    pollRef.current = setInterval(fetchOnce, 2000);
  }

  const cmd = linkToken ? `jot link ${linkToken}` : "";

  return (
    <div class="register-shell">
      <div class="register-card">
        <div style={{ display: "flex", alignItems: "center", gap: "0.5rem", marginBottom: "1.25rem" }}>
          <BookOpen size={20} />
          <strong style={{ fontSize: "1.1rem" }}>jot</strong>
        </div>

        {mode === "choice" && (
          <>
            <h2 style={{ marginBottom: "0.5rem" }}>{t("register.welcome")}</h2>
            <p style={{ fontSize: "0.85rem", color: "var(--text-muted)", marginBottom: "1.25rem" }}>
              {t("register.whatToDo")}
            </p>
            <div style={{ display: "flex", flexDirection: "column", gap: "0.6rem" }}>
              <button
                class="btn-primary"
                style={{ justifyContent: "center", padding: "0.6rem" }}
                onClick={() => { setMode("loading"); attemptRegister(); }}
              >
                {t("register.createAccount")}
              </button>
              <button
                style={{ justifyContent: "center", padding: "0.6rem" }}
                onClick={initLink}
              >
                <Link size={14} /> {t("register.linkAccount")}
              </button>
              <button
                style={{ justifyContent: "center", padding: "0.6rem" }}
                onClick={() => { setCodeStatus(null); setMode("join_by_code"); }}
              >
                <Hash size={14} /> J'ai un code de jumelage
              </button>
            </div>
          </>
        )}

        {mode === "loading" && (
          <p style={{ color: "var(--text-muted)" }}>
            <RefreshCw size={13} style={{ display: "inline", animation: "spin 1s linear infinite" }} /> {t("register.connecting")}
          </p>
        )}

        {(mode === "invite_required" || mode === "registration_closed") && (
          <>
            <h2 style={{ marginBottom: "0.75rem" }}>{t("register.createAccountTitle")}</h2>

            {inviteError && (
              <p style={{ color: "var(--danger)", fontSize: "0.85rem", marginBottom: "0.5rem" }}>{inviteError}</p>
            )}
            {error && (
              <p style={{ color: "var(--danger)", fontSize: "0.85rem", marginBottom: "0.5rem" }}>{error}</p>
            )}

            {mode === "invite_required" && (
              <>
                <p style={{ fontSize: "0.85rem", color: "var(--text-muted)", marginBottom: "0.75rem" }}>
                  {t("register.enterInviteToken")}
                </p>
                <div style={{ display: "flex", gap: "0.4rem", marginBottom: "0.75rem" }}>
                  <input
                    type="text"
                    placeholder={t("register.inviteTokenPlaceholder")}
                    value={inviteInput}
                    onInput={(e) => setInviteInput((e.target as HTMLInputElement).value)}
                    onKeyDown={(e) => { if (e.key === "Enter") attemptRegister(inviteInput.trim()); }}
                    style={{ flex: 1 }}
                  />
                  <button
                    class="btn-primary"
                    onClick={() => attemptRegister(inviteInput.trim())}
                    disabled={!inviteInput.trim()}
                  >
                    {t("register.join")}
                  </button>
                </div>
              </>
            )}

            {mode === "registration_closed" && (
              <p style={{ fontSize: "0.85rem", color: "var(--text-muted)", marginBottom: "0.75rem" }}>
                {t("register.registrationClosed")}
              </p>
            )}

            <button
              onClick={() => setMode("choice")}
              style={{ marginTop: "0.5rem", fontSize: "0.8rem" }}
            >
              {t("register.back")}
            </button>
          </>
        )}

        {mode === "join_by_code" && (
          <>
            <h2 style={{ marginBottom: "0.5rem" }}>Saisir le code de jumelage</h2>
            {(!window.isSecureContext || !window.crypto?.subtle) && (
              <div
                style={{
                  background: "var(--danger-bg, #fde2e2)",
                  border: "1px solid var(--danger, #d23)",
                  color: "var(--danger, #d23)",
                  padding: "0.5rem 0.75rem",
                  borderRadius: "0.5rem",
                  fontSize: "0.78rem",
                  marginBottom: "0.75rem",
                  lineHeight: 1.35,
                }}
              >
                ⚠ Contexte HTTP non-sécurisé : la crypto Web est désactivée
                par le navigateur. Le link va fonctionner mais le partage E2E
                exigera de servir le serveur en <code>HTTPS</code> ou via
                <code> localhost</code>.
              </div>
            )}
            <p style={{ fontSize: "0.85rem", color: "var(--text-muted)", marginBottom: "0.75rem" }}>
              Tape le code à 4 chiffres affiché sur l'appareil déjà connecté.
            </p>
            <div style={{ display: "flex", gap: "0.4rem", marginBottom: "0.75rem" }}>
              <input
                type="text"
                inputMode="numeric"
                pattern="[0-9]*"
                maxLength={4}
                placeholder="0000"
                value={codeInput}
                onInput={(e) => {
                  const v = (e.target as HTMLInputElement).value.replace(/\D/g, "").slice(0, 4);
                  setCodeInput(v);
                  if (v.length === 4) tryCode(v);
                }}
                onKeyDown={(e) => { if (e.key === "Enter") tryCode(codeInput); }}
                style={{
                  flex: 1,
                  fontSize: "1.5rem",
                  letterSpacing: "0.6rem",
                  textAlign: "center",
                  fontFamily: "monospace",
                }}
                autoFocus
              />
              <button class="btn-primary" disabled={codeInput.length !== 4} onClick={() => tryCode(codeInput)}>
                Lier
              </button>
            </div>
            {codeStatus && (
              <p style={{ fontSize: "0.85rem", color: "var(--text-muted)", marginBottom: "0.5rem" }}>
                <RefreshCw size={11} style={{ display: "inline", animation: "spin 2s linear infinite", marginRight: "0.3rem" }} />
                {codeStatus}
              </p>
            )}
            <button
              onClick={() => { if (pollRef.current) clearInterval(pollRef.current); setMode("choice"); }}
              style={{ marginTop: "0.5rem", fontSize: "0.8rem" }}
            >
              {t("register.back")}
            </button>
          </>
        )}

        {mode === "link" && (
          <>
            <h2 style={{ marginBottom: "0.75rem" }}>{t("register.linkDevice")}</h2>
            {error ? (
              <p style={{ color: "var(--danger)" }}>{error}</p>
            ) : linkToken ? (
              <>
                <p style={{ marginBottom: "0.5rem", fontSize: "0.85rem", color: "var(--text-muted)" }}>
                  {t("register.runInTerminal")}
                </p>
                <div class="register-cmd">{cmd}</div>
                <QrCode text={cmd} size={160} />
                <p class="register-hint" style={{ marginTop: "0.75rem" }}>
                  <RefreshCw size={11} style={{ display: "inline", animation: "spin 2s linear infinite" }} /> {t("register.waitingForConfirmation")}
                </p>
                <button
                  onClick={() => { clearInterval(pollRef.current!); setLinkToken(null); setMode("choice"); }}
                  style={{ marginTop: "0.75rem", fontSize: "0.8rem" }}
                >
                  {t("register.back")}
                </button>
              </>
            ) : (
              <p style={{ color: "var(--text-muted)" }}>{t("register.initialising")}</p>
            )}
          </>
        )}
      </div>
      <style>{`@keyframes spin { to { transform: rotate(360deg); } }`}</style>
    </div>
  );
}
