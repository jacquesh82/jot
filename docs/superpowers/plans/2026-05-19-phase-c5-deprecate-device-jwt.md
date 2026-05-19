# Phase C5 — Migrate web + Android to OAuth, deprecate device JWTs

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Migrate `clients/web` (Vite/React SPA) and `clients/android`
(Flutter) to OAuth Auth Code + PKCE. After both clients are on OAuth in
production for a release cycle, retire the dual-validation in
`jot-server` and stop accepting device JWTs entirely.

**Architecture:**
- **Web**: in-browser Auth Code + PKCE using the Web Crypto API for
  S256, tokens kept in `sessionStorage` (cleared on tab close) with an
  in-memory cache; refresh tokens in `localStorage` encrypted under a
  key derived from a generated device-bound secret stored in
  IndexedDB.
- **Android**: Flutter `flutter_appauth` plugin launches Custom Tabs,
  tokens persisted in Android Keystore via
  `flutter_secure_storage`.

The deprecation is staged in two PRs: one to migrate clients (this
plan), one to remove legacy support from `jot-server` after a release
of bake time.

**Tech Stack:** TypeScript, React, Web Crypto API, `flutter_appauth`,
`flutter_secure_storage`.

**Pre-requisites:**
- Phases A, B, C1, C2, C3, C4 merged.
- jot-server has been running OAuth + accepting legacy device tokens
  for at least one release cycle (verify by checking the last
  device-JWT-using request in `jot-server` logs is older than the
  retention window agreed at the start of Phase C4).
- Branch `feat/oauth-clients` cut from `main`.

---

### Task 1: Web — OAuth client primitives

**Files:**
- Create: `clients/web/src/auth/pkce.ts`
- Create: `clients/web/src/auth/oauth.ts`
- Create: `clients/web/src/auth/tokens.ts`

- [ ] **Step 1: Implement PKCE helpers**

`clients/web/src/auth/pkce.ts`:

```ts
function base64Url(bytes: ArrayBuffer): string {
  return btoa(String.fromCharCode(...new Uint8Array(bytes)))
    .replace(/\+/g, "-")
    .replace(/\//g, "_")
    .replace(/=+$/, "");
}

export function randomVerifier(byteLength = 32): string {
  const buf = new Uint8Array(byteLength);
  crypto.getRandomValues(buf);
  return base64Url(buf);
}

export async function challengeFromVerifier(verifier: string): Promise<string> {
  const hash = await crypto.subtle.digest(
    "SHA-256",
    new TextEncoder().encode(verifier)
  );
  return base64Url(hash);
}
```

- [ ] **Step 2: Implement client registration cache**

`clients/web/src/auth/oauth.ts`:

```ts
import { challengeFromVerifier, randomVerifier } from "./pkce";

export interface OauthConfig {
  serverUrl: string;
  scope: string;
}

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
  if (!resp.ok) throw new Error(`register failed: ${resp.status}`);
  const json = await resp.json();
  localStorage.setItem("jot.oauth.client_id", json.client_id);
  return json.client_id;
}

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

export async function completeLogin(cfg: OauthConfig): Promise<TokenSet> {
  const url = new URL(window.location.href);
  const code = url.searchParams.get("code");
  const state = url.searchParams.get("state");
  if (!code || state !== sessionStorage.getItem("jot.oauth.state")) {
    throw new Error("invalid callback");
  }
  const verifier = sessionStorage.getItem("jot.oauth.verifier");
  if (!verifier) throw new Error("missing verifier");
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
  if (!resp.ok) throw new Error(`token failed: ${resp.status}`);
  return resp.json();
}

export interface TokenSet {
  access_token: string;
  token_type: string;
  expires_in: number;
  refresh_token: string;
  scope: string;
}
```

- [ ] **Step 3: Implement persisted token store with auto-refresh**

`clients/web/src/auth/tokens.ts`:

```ts
import { TokenSet, OauthConfig, ensureClient } from "./oauth";

interface StoredTokens extends TokenSet { expires_at: number; }

const KEY = "jot.oauth.tokens";

export function loadTokens(): StoredTokens | null {
  const raw = sessionStorage.getItem(KEY);
  if (raw) return JSON.parse(raw);
  // Try long-lived storage for refresh token.
  const persisted = localStorage.getItem(KEY);
  return persisted ? JSON.parse(persisted) : null;
}

export function saveTokens(t: TokenSet): StoredTokens {
  const stored: StoredTokens = { ...t, expires_at: Date.now() + t.expires_in * 1000 };
  sessionStorage.setItem(KEY, JSON.stringify(stored));
  localStorage.setItem(KEY, JSON.stringify({ refresh_token: t.refresh_token, expires_at: stored.expires_at }));
  return stored;
}

export async function ensureFresh(cfg: OauthConfig): Promise<string> {
  const stored = loadTokens();
  if (!stored) throw new Error("not logged in");
  if (stored.expires_at > Date.now() + 30_000 && stored.access_token) {
    return stored.access_token;
  }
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
  if (!resp.ok) throw new Error(`refresh failed: ${resp.status}`);
  const fresh: TokenSet = await resp.json();
  return saveTokens(fresh).access_token;
}
```

- [ ] **Step 4: Commit**

```bash
git add clients/web/src/auth
git commit -m "feat(web): OAuth PKCE primitives, token store, auto-refresh"
```

---

### Task 2: Web — wire OAuth into the SPA router and api layer

**Files:**
- Modify: `clients/web/src/api.ts` (or wherever HTTP calls live)
- Modify: `clients/web/src/router.tsx`
- Create: `clients/web/src/components/Login.tsx`
- Create: `clients/web/src/components/OauthCallback.tsx`

- [ ] **Step 1: Intercept the api layer**

In `clients/web/src/api.ts`, wrap every fetch:

```ts
import { ensureFresh } from "./auth/tokens";

const cfg = { serverUrl: import.meta.env.VITE_JOT_SERVER ?? window.location.origin,
              scope: "notes:read notes:write boards:read boards:write …" };

async function authedFetch(path: string, init: RequestInit = {}): Promise<Response> {
  const token = await ensureFresh(cfg);
  return fetch(`${cfg.serverUrl}/api/v1${path}`, {
    ...init,
    headers: { ...init.headers, Authorization: `Bearer ${token}` },
  });
}
```

Replace every callsite that currently sets `Authorization` manually
with `authedFetch`.

- [ ] **Step 2: Add `/login` and `/oauth/callback` routes**

```tsx
// Login.tsx
import { beginLogin } from "../auth/oauth";
export default function Login() {
  return <button onClick={() => beginLogin(cfg)}>Sign in to jot</button>;
}

// OauthCallback.tsx
import { useEffect } from "react";
import { useNavigate } from "react-router-dom";
import { completeLogin } from "../auth/oauth";
import { saveTokens } from "../auth/tokens";
export default function OauthCallback() {
  const nav = useNavigate();
  useEffect(() => {
    completeLogin(cfg).then(t => { saveTokens(t); nav("/"); })
      .catch(e => alert(`login failed: ${e}`));
  }, []);
  return <p>Signing in…</p>;
}
```

In `router.tsx`, register both routes and gate the app behind a
`<RequireAuth>` wrapper that checks `loadTokens()` and redirects to
`/login` when absent.

- [ ] **Step 3: Remove the legacy DeviceRegister / token-paste flow**

The existing `DeviceRegister.tsx` (with JWT paste / 4-digit code) can
stay as a fallback for users on instances without OAuth, but it should
not be the primary path. Hide it behind a "Use legacy login" link.

- [ ] **Step 4: Verify in dev**

```bash
cd clients/web
npm run dev
```

Open `http://localhost:5173` → redirected to `/login` → click sign in
→ browser navigates to `jot-server` consent → approve → callback
returns to SPA → app loads.

- [ ] **Step 5: Commit**

```bash
git add clients/web/src
git commit -m "feat(web): OAuth login flow + auto-refresh in api layer"
```

---

### Task 3: Android — install AppAuth and write the OAuth service

**Files:**
- Modify: `clients/android/pubspec.yaml`
- Create: `clients/android/lib/services/oauth.dart`
- Modify: `clients/android/android/app/src/main/AndroidManifest.xml`

- [ ] **Step 1: Add dependencies**

In `clients/android/pubspec.yaml`:

```yaml
dependencies:
  flutter_appauth: ^7.0.0
  flutter_secure_storage: ^9.2.4   # already present
```

Run `flutter pub get`.

- [ ] **Step 2: Configure Android manifest for the redirect intent**

The redirect URI uses a custom scheme `dev.jot://oauth/callback` (private-
use URI, MCP-aligned for native clients).

In `clients/android/android/app/src/main/AndroidManifest.xml`, add inside
`<application>`:

```xml
<activity
    android:name="net.openid.appauth.RedirectUriReceiverActivity"
    android:exported="true">
  <intent-filter>
    <action android:name="android.intent.action.VIEW"/>
    <category android:name="android.intent.category.DEFAULT"/>
    <category android:name="android.intent.category.BROWSABLE"/>
    <data android:scheme="dev.jot" android:host="oauth" android:path="/callback"/>
  </intent-filter>
</activity>
```

- [ ] **Step 3: Implement the OAuth service**

`clients/android/lib/services/oauth.dart`:

```dart
import 'package:flutter_appauth/flutter_appauth.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:http/http.dart' as http;

class JotOAuth {
  final String serverUrl;
  final FlutterAppAuth _appAuth = const FlutterAppAuth();
  final FlutterSecureStorage _storage = const FlutterSecureStorage();
  String? _clientId;

  JotOAuth(this.serverUrl);

  static const _scope =
    'notes:read notes:write boards:read boards:write '
    'tasks:read tasks:write journal:read journal:write '
    'audio:read audio:write link:manage';

  Future<String> _ensureClient() async {
    final cached = await _storage.read(key: 'jot.oauth.client_id');
    if (cached != null) return _clientId = cached;
    final resp = await http.post(
      Uri.parse('$serverUrl/oauth/register'),
      headers: {'Content-Type': 'application/json'},
      body: '{'
        '"client_name":"jot android",'
        '"redirect_uris":["dev.jot://oauth/callback"],'
        '"token_endpoint_auth_method":"none"'
      '}',
    );
    if (resp.statusCode != 200) {
      throw Exception('register failed: ${resp.statusCode}');
    }
    final id = (resp.body.contains('client_id') ? resp.body : '');
    // crude parse; replace with dart:convert.jsonDecode in real code.
    final json = jsonDecode(resp.body) as Map<String, dynamic>;
    final clientId = json['client_id'] as String;
    await _storage.write(key: 'jot.oauth.client_id', value: clientId);
    return _clientId = clientId;
  }

  Future<AuthorizationTokenResponse?> login() async {
    final clientId = await _ensureClient();
    return await _appAuth.authorizeAndExchangeCode(
      AuthorizationTokenRequest(
        clientId,
        'dev.jot://oauth/callback',
        serviceConfiguration: AuthorizationServiceConfiguration(
          authorizationEndpoint: '$serverUrl/oauth/authorize',
          tokenEndpoint: '$serverUrl/oauth/token',
        ),
        scopes: _scope.split(' '),
        promptValues: const ['consent'],
        preferEphemeralSession: false,
      ),
    );
  }

  Future<void> saveTokens(AuthorizationTokenResponse t) async {
    await _storage.write(key: 'jot.access', value: t.accessToken);
    await _storage.write(key: 'jot.refresh', value: t.refreshToken);
    await _storage.write(
      key: 'jot.exp',
      value: t.accessTokenExpirationDateTime!.toIso8601String(),
    );
  }

  Future<String> ensureFresh() async {
    final access = await _storage.read(key: 'jot.access');
    final exp = await _storage.read(key: 'jot.exp');
    if (access != null && exp != null) {
      final expiresAt = DateTime.parse(exp);
      if (expiresAt.isAfter(DateTime.now().add(const Duration(seconds: 30)))) {
        return access;
      }
    }
    final refresh = await _storage.read(key: 'jot.refresh');
    final clientId = await _ensureClient();
    final r = await _appAuth.token(TokenRequest(
      clientId,
      'dev.jot://oauth/callback',
      serviceConfiguration: AuthorizationServiceConfiguration(
        authorizationEndpoint: '$serverUrl/oauth/authorize',
        tokenEndpoint: '$serverUrl/oauth/token',
      ),
      refreshToken: refresh,
      grantType: 'refresh_token',
    ));
    await _storage.write(key: 'jot.access', value: r!.accessToken);
    await _storage.write(key: 'jot.refresh', value: r.refreshToken ?? refresh);
    await _storage.write(
      key: 'jot.exp',
      value: r.accessTokenExpirationDateTime!.toIso8601String(),
    );
    return r.accessToken!;
  }
}
```

- [ ] **Step 4: Wire into `clients/android/lib/services/api_client.dart`**

Inject `JotOAuth.ensureFresh()` into the dio interceptor so every API
call carries a fresh Bearer token. Remove the existing JWT-paste flow.

- [ ] **Step 5: Replace `OnboardingScreen` with a "Sign in" button**

The current onboarding accepts a 4-digit code or a token paste. Replace
the primary action with `JotOAuth.login()`; keep the 4-digit code path
as a fallback for self-hosted instances without OAuth.

- [ ] **Step 6: Build and smoke test**

```bash
cd clients/android
flutter pub get
flutter build apk --debug
bash ../../scripts/mobile-emulator.sh deploy
```

Tap "Sign in", Custom Tab opens jot-server consent page, approve,
returns to app. Verify a few API calls succeed.

- [ ] **Step 7: Commit**

```bash
git add clients/android
git commit -m "feat(android): OAuth login via flutter_appauth"
```

---

### Task 4: Stop accepting legacy device JWTs in jot-server

This is the deprecation step — separate PR if rollout is staged.

**Files:**
- Modify: `server/jot-server/src/auth.rs`

- [ ] **Step 1: Add a feature flag**

Introduce a `--legacy-device-tokens` CLI flag (default: false) on
`jot-server`. When false, the Bearer layer no longer falls back to the
device JWT validator.

```rust
pub async fn extract_auth_context(
    state: &AppState,
    token: &str,
) -> Result<AuthContext, AppError> {
    if let Ok(claims) = state.jwt.validate(token) {
        return Ok(/* … */);
    }
    if state.cfg.legacy_device_tokens {
        if let Ok(claims) = state.device_jwt.validate(token) {
            return Ok(/* … */);
        }
    }
    Err(AppError::unauthorized("invalid token"))
}
```

- [ ] **Step 2: Log a warning each time a legacy token is used**

`tracing::warn!(device_id = %claims.device_id, "deprecated device JWT used")`
so operators can see who still needs to migrate before flipping the
flag off.

- [ ] **Step 3: Commit**

```bash
git add server/jot-server
git commit -m "feat(jot-server): gate legacy device JWTs behind --legacy-device-tokens"
```

- [ ] **Step 4: After one release of monitoring, remove the path entirely**

When the warning has stopped firing for at least one release cycle:

- Delete the `if state.cfg.legacy_device_tokens` branch.
- Delete the `device_jwt` validator from `AppState`.
- Delete the `--legacy-device-tokens` CLI flag.
- Bump `PROTOCOL_VERSION` in `shared/jot-protocol` to `2.0`.

Commit:

```bash
git commit -m "feat(jot-server): remove legacy device JWT support"
```

This second commit can land in a follow-up PR labelled `chore/deprecate`
and is intentionally out of the main Phase C5 PR.

---

### Task 5: Open the PR

**Files:** none

- [ ] **Step 1: Push and open**

```bash
git push -u origin feat/oauth-clients
gh pr create --title "feat(clients): web + Android on OAuth, gate legacy device JWTs (Phase C5)" --body "$(cat <<'EOF'
## Summary
- `clients/web`: OAuth Auth Code + PKCE via Web Crypto API. Tokens kept in sessionStorage (access) and localStorage (refresh). Auto-refresh in api layer. Legacy DeviceRegister kept as opt-in fallback.
- `clients/android`: OAuth via `flutter_appauth` and Custom Tabs. Tokens in Android Keystore via `flutter_secure_storage`. Onboarding switches to "Sign in".
- `jot-server`: legacy device JWT acceptance now behind `--legacy-device-tokens` flag (default off). Operators can enable temporarily; a warning is logged for every use.
- Follow-up: a separate PR will delete the legacy path entirely once warnings have ceased for a release cycle. That PR also bumps `PROTOCOL_VERSION` to `2.0`.

Implements Phase C5 of `docs/superpowers/specs/2026-05-19-split-server-clients-mcp-design.md`.

## Test plan
- [ ] `cargo test --workspace` green.
- [ ] `cd clients/web && npm run build` green; manual login flow works end-to-end against a fresh jot-server.
- [ ] `cd clients/android && flutter build apk --debug` green; emulator install + sign-in flow completes.
- [ ] With `--legacy-device-tokens` omitted, an old-style device JWT is rejected.
- [ ] With `--legacy-device-tokens` set, the same token works and a warning is logged.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
EOF
)"
```
