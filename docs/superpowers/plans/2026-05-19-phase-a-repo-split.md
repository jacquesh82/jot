# Phase A — Repo Split (file moves) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Physically reorganize the repo into `shared/`, `server/`, `clients/`
folders (with non-Rust clients colocated). No semantic change: `cargo build
--workspace`, `cargo test --workspace`, Flutter APK build and SPA build must
all keep passing identically.

**Architecture:** Single virtual Cargo workspace at the root listing every
crate by full path. Sub-folders (`shared/`, `server/`, `clients/`) are
organizational only — no nested Cargo workspaces. Crate package names stay
identical (`api`, `storage`, `detect`, `cli`, `jot-core`, `jot-mobile-ffi`)
to minimize blast radius; renames are deferred to a follow-up PR.

**Tech Stack:** Cargo workspace, `git mv`, bash scripts, GitHub Actions
YAML, Flutter, Vite.

**Pre-requisites (must be true before starting Task 1):**
- `feat/backlinks` is merged into `main`.
- Working tree is clean (`git status` empty).
- You are on `main` and up to date with `origin/main`.

**Known boundary violation (intentional, fixed in Phase B/C):** After the
move, `clients/jot-cli` still depends on `server/api` (because the current
`jot` binary embeds the HTTP server via `api = { path = "../api" }`). This
crosses the server/clients boundary on purpose for Phase A — we keep
behaviour identical. Phase B/C will replace this dependency with
`shared/jot-protocol` and extract the embedded-server entrypoint into
`server/jot-server`.

---

### Task 1: Create branch and capture baseline

**Files:** none (read-only)

- [ ] **Step 1: Create the working branch**

```bash
git switch main
git pull --ff-only
git switch -c chore/repo-split
```

- [ ] **Step 2: Confirm baseline cargo build/tests pass**

Run: `cargo build --workspace --all-targets 2>&1 | tee /tmp/baseline-build.log`
Expected: build succeeds with no errors.

Run: `cargo test --workspace --no-fail-fast 2>&1 | tee /tmp/baseline-test.log`
Expected: all tests pass. Save the pass/fail counts — these are the numbers
the post-move runs must match exactly.

- [ ] **Step 3: Capture baseline binary list**

Run: `cargo metadata --format-version 1 --no-deps | jq -r '.packages[] | "\(.name) \(.targets | map(.name) | join(","))"' | sort > /tmp/baseline-packages.txt`
Expected: a file listing every package and its targets. Used for verification later.

- [ ] **Step 4: Commit nothing yet — just snapshot**

No commit. The baseline files in `/tmp/` are reference material for the verification tasks.

---

### Task 2: Create top-level directory skeleton

**Files:**
- Create: `shared/.gitkeep`
- Create: `server/.gitkeep`
- Create: `clients/.gitkeep`

- [ ] **Step 1: Create the three top-level folders**

```bash
mkdir -p shared server clients
touch shared/.gitkeep server/.gitkeep clients/.gitkeep
```

- [ ] **Step 2: Stage and commit the skeleton**

```bash
git add shared/.gitkeep server/.gitkeep clients/.gitkeep
git commit -m "chore(repo-split): create shared/ server/ clients/ skeleton"
```

The `.gitkeep` files are removed in Task 3+ as real content lands.

---

### Task 3: Move `jot-core` into `shared/`

**Files:**
- Move: `crates/core/` → `shared/jot-core/`
- Modify: `Cargo.toml` (workspace `members`)

- [ ] **Step 1: Git-move the crate directory**

```bash
git mv crates/core shared/jot-core
rm shared/.gitkeep
```

- [ ] **Step 2: Update workspace root `Cargo.toml` `members` entry**

In `Cargo.toml` at the repo root, replace the line `"crates/core",` with
`"shared/jot-core",`. Full members block should now read:

```toml
members = [
    "shared/jot-core",
    "crates/detect",
    "crates/storage",
    "crates/api",
    "crates/cli",
    "crates/mobile-ffi",
]
```

- [ ] **Step 3: Update every `path = "../core"` reference**

Find all dependents:

```bash
grep -rln 'path = "../core"' crates/
```

Expected matches (5 files): `crates/api/Cargo.toml`, `crates/storage/Cargo.toml`,
`crates/detect/Cargo.toml`, `crates/cli/Cargo.toml`, `crates/mobile-ffi/Cargo.toml`.

In each, replace `path = "../core"` with `path = "../../shared/jot-core"`.

- [ ] **Step 4: Verify the workspace still builds and tests pass**

Run: `cargo build --workspace --all-targets`
Expected: succeeds, same as baseline.

Run: `cargo test --workspace --no-fail-fast`
Expected: same pass/fail counts as `/tmp/baseline-test.log`.

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "chore(repo-split): move jot-core to shared/"
```

---

### Task 4: Move server crates (`api`, `storage`, `detect`)

**Files:**
- Move: `crates/api/` → `server/api/`
- Move: `crates/storage/` → `server/storage/`
- Move: `crates/detect/` → `server/detect/`
- Modify: `Cargo.toml` (workspace members)
- Modify: `server/api/Cargo.toml`, `server/storage/Cargo.toml`,
  `server/detect/Cargo.toml`, `crates/cli/Cargo.toml`,
  `crates/mobile-ffi/Cargo.toml`

- [ ] **Step 1: Git-move the three server crates**

```bash
git mv crates/storage server/storage
git mv crates/detect server/detect
git mv crates/api server/api
rm server/.gitkeep
```

- [ ] **Step 2: Update workspace root `Cargo.toml` members**

Replace `crates/api`, `crates/storage`, `crates/detect` with `server/api`,
`server/storage`, `server/detect`:

```toml
members = [
    "shared/jot-core",
    "server/detect",
    "server/storage",
    "server/api",
    "crates/cli",
    "crates/mobile-ffi",
]
```

- [ ] **Step 3: Update `path = "../core"` (now `../../shared/jot-core`) inside the moved crates**

The moved crates are still pointing at `path = "../../shared/jot-core"`,
which from `server/api/Cargo.toml` is still correct (`server/api/../../shared/jot-core` → `shared/jot-core`). No change needed for those.

But `path = "../storage"` and `path = "../api"` references inside the moved
crates need to become same-level:

Check what changed paths exist:

```bash
grep -nE 'path = "\.\.(/[^"]+)"' server/api/Cargo.toml server/storage/Cargo.toml server/detect/Cargo.toml
```

In `server/api/Cargo.toml`: `storage = { path = "../storage" }` stays
correct (sibling). `jot-core = { path = "../../shared/jot-core" }` is correct.

In `server/storage/Cargo.toml`: `jot-core = { path = "../../shared/jot-core" }` correct.

In `server/detect/Cargo.toml`: same.

- [ ] **Step 4: Update dependents that still live under `crates/`**

`crates/cli/Cargo.toml` currently has:

```toml
jot-core = { path = "../../shared/jot-core" }
storage  = { path = "../storage" }
api      = { path = "../api" }
```

Update the two server deps:

```toml
jot-core = { path = "../../shared/jot-core" }
storage  = { path = "../../server/storage" }
api      = { path = "../../server/api" }
```

`crates/mobile-ffi/Cargo.toml` only depends on `jot-core` — no change.

- [ ] **Step 5: Verify build and tests**

Run: `cargo build --workspace --all-targets`
Expected: succeeds.

Run: `cargo test --workspace --no-fail-fast`
Expected: matches baseline.

- [ ] **Step 6: Commit**

```bash
git add -A
git commit -m "chore(repo-split): move api, storage, detect to server/"
```

---

### Task 5: Move client Rust crates (`cli`, `mobile-ffi`)

**Files:**
- Move: `crates/cli/` → `clients/jot-cli/`
- Move: `crates/mobile-ffi/` → `clients/mobile-ffi/`
- Modify: `Cargo.toml` (workspace members)
- Modify: `clients/jot-cli/Cargo.toml`, `clients/mobile-ffi/Cargo.toml`

- [ ] **Step 1: Git-move both client crates**

```bash
git mv crates/cli clients/jot-cli
git mv crates/mobile-ffi clients/mobile-ffi
rm clients/.gitkeep
```

- [ ] **Step 2: Confirm `crates/` is now empty and remove it**

```bash
ls crates/
```

Expected output: empty.

```bash
rmdir crates
```

- [ ] **Step 3: Update workspace root `Cargo.toml`**

Final members list:

```toml
members = [
    "shared/jot-core",
    "server/detect",
    "server/storage",
    "server/api",
    "clients/jot-cli",
    "clients/mobile-ffi",
]
```

- [ ] **Step 4: Update path dependencies inside `clients/jot-cli/Cargo.toml`**

The relative paths shift by one level deeper for the `shared/` and
`server/` references because the crate dir is the same depth (still under
a top-level folder). Let me recompute from `clients/jot-cli/Cargo.toml`:

- `../../shared/jot-core` → from `clients/jot-cli/` that's correct (`../../shared/jot-core`).
- `../../server/storage` → correct.
- `../../server/api` → correct.

So the values set in Task 4 Step 4 are still correct after the physical
move. Verify by inspecting the file:

```bash
grep -nE 'path = ' clients/jot-cli/Cargo.toml
```

Expected:

```
jot-core = { path = "../../shared/jot-core" }
storage  = { path = "../../server/storage" }
api      = { path = "../../server/api" }
```

- [ ] **Step 5: Update path dependencies inside `clients/mobile-ffi/Cargo.toml`**

Only one dep:

```toml
jot-core = { path = "../../shared/jot-core" }
```

Verify:

```bash
grep -nE 'path = ' clients/mobile-ffi/Cargo.toml
```

- [ ] **Step 6: Verify build and tests**

Run: `cargo build --workspace --all-targets`
Expected: succeeds.

Run: `cargo test --workspace --no-fail-fast`
Expected: matches baseline.

Run: `cargo metadata --format-version 1 --no-deps | jq -r '.packages[] | "\(.name) \(.targets | map(.name) | join(","))"' | sort > /tmp/post-move-packages.txt && diff /tmp/baseline-packages.txt /tmp/post-move-packages.txt`
Expected: no diff (package names and targets identical).

- [ ] **Step 7: Commit**

```bash
git add -A
git commit -m "chore(repo-split): move cli, mobile-ffi to clients/; drop crates/"
```

---

### Task 6: Move non-Rust client dirs (`spa`, `mobile`, `website`)

**Files:**
- Move: `spa/` → `clients/web/`
- Move: `mobile/` → `clients/android/`
- Move: `website/` → `clients/website/`

- [ ] **Step 1: Git-move the three directories**

```bash
git mv spa clients/web
git mv mobile clients/android
git mv website clients/website
```

- [ ] **Step 2: Verify Cargo workspace still builds (nothing changed for Rust)**

Run: `cargo build --workspace`
Expected: succeeds, no recompilation needed.

- [ ] **Step 3: Verify SPA still builds from new location**

```bash
cd clients/web
npm ci
npm run build
cd -
```

Expected: build succeeds, writes to `clients/web/dist/`.

- [ ] **Step 4: Verify Flutter app still builds from new location**

```bash
cd clients/android
flutter pub get
flutter build apk --debug
cd -
```

Expected: APK at `clients/android/build/app/outputs/flutter-apk/app-debug.apk`.

If this fails because the Android Gradle config has absolute path references
to old `mobile/` paths inside `clients/android/android/`, those files are
generated by `flutter create` and only contain relative paths — should be
fine. If not, investigate before continuing.

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "chore(repo-split): move spa, mobile, website under clients/"
```

---

### Task 7: Update shell scripts

**Files:**
- Modify: `scripts/_common.sh`
- Modify: `scripts/build-spa.sh`
- Modify: `scripts/mobile-emulator.sh`
- Modify: `scripts/setup-android-dev.sh`
- Modify: `scripts/android-x86.sh`
- Modify: `scripts/jot-server.sh`
- Modify: `scripts/build-linux-x86_64.sh`, `scripts/build-linux-aarch64.sh`,
  `scripts/build-macos-x86_64.sh`, `scripts/build-macos-aarch64.sh`,
  `scripts/build-windows-x86_64.sh`, `scripts/build-all.sh`,
  `scripts/lan-bridge.sh`, `scripts/lan-expose.sh`

- [ ] **Step 1: List every script reference to old paths**

```bash
grep -nE 'crates/(api|cli|core|storage|detect|mobile-ffi)|(^|[^a-z])spa(/|$)|(^|[^a-z])mobile(/|$)|(^|[^a-z])website(/|$)' scripts/*.sh
```

Save the output. Each match is a substitution to make.

- [ ] **Step 2: Apply substitutions**

For each match, apply the rewrite rule:

| Old                              | New                                   |
|----------------------------------|---------------------------------------|
| `crates/api`                     | `server/api`                          |
| `crates/storage`                 | `server/storage`                      |
| `crates/detect`                  | `server/detect`                       |
| `crates/core`                    | `shared/jot-core`                     |
| `crates/cli`                     | `clients/jot-cli`                     |
| `crates/mobile-ffi`              | `clients/mobile-ffi`                  |
| `cd spa` / `spa/`                | `clients/web/`                        |
| `cd mobile` / `mobile/`          | `clients/android/`                    |
| `cd website` / `website/`        | `clients/website/`                    |

Use `sed -i` per file, but verify each substitution by re-running
the `grep` from Step 1 to make sure nothing was missed and no false positive
(e.g. `mobile-` in `mobile-emulator.sh` filename references — those are
fine in comments referring to the script itself, not paths).

- [ ] **Step 3: Re-run the grep to confirm zero residual references**

```bash
grep -nE 'crates/(api|cli|core|storage|detect|mobile-ffi)|(^|[^a-z])spa(/|$)|(^|[^a-z])mobile(/|$)|(^|[^a-z])website(/|$)' scripts/*.sh
```

Expected: no output (or only comments where the word appears in prose, not
a path).

- [ ] **Step 4: Smoke-test the two most-used scripts**

Run: `bash scripts/build-spa.sh`
Expected: succeeds, populates `clients/web/dist/` (or wherever the script
outputs after the rewrite).

Run: `bash scripts/mobile-emulator.sh deploy` (only if emulator is up — if
not, skip and document)
Expected: builds APK + installs to the running emulator.

- [ ] **Step 5: Commit**

```bash
git add scripts/
git commit -m "chore(repo-split): update scripts to new paths"
```

---

### Task 8: Update GitHub Actions workflows

**Files:**
- Modify: `.github/workflows/ci.yml`
- Modify: `.github/workflows/android-debug.yml`
- Modify: `.github/workflows/release.yml`

- [ ] **Step 1: List every workflow reference to old paths**

```bash
grep -nE 'crates/|(^|[^a-z])spa(/|:)|(^|[^a-z])mobile(/|:)|(^|[^a-z])website(/|:)|working-directory: (mobile|spa|website)' .github/workflows/*.yml
```

- [ ] **Step 2: Apply substitutions in `android-debug.yml`**

Known matches:

| Line | Old                              | New                                       |
|-----|----------------------------------|-------------------------------------------|
| 13  | `'mobile/**'`                    | `'clients/android/**'`                    |
| 14  | `'crates/mobile-ffi/**'`         | `'clients/mobile-ffi/**'`                 |
| 15  | `'crates/core/**'`               | `'shared/jot-core/**'`                    |
| 70  | `working-directory: mobile`      | `working-directory: clients/android`      |
| 76  | `mkdir -p mobile/android/...`    | `mkdir -p clients/android/android/...`    |
| 78  | `-o mobile/android/...`          | `-o clients/android/android/...`          |
| 80  | `ls -lh mobile/android/...`      | `ls -lh clients/android/android/...`      |
| 83,88,93 | `working-directory: mobile`  | `working-directory: clients/android`      |
| 106 | `path: mobile/${{ ... }}`        | `path: clients/android/${{ ... }}`        |

Verify line numbers — they may have drifted; use the grep output as the
authority.

- [ ] **Step 3: Apply substitutions in `ci.yml`**

`ci.yml` line 19 calls `bash scripts/build-spa.sh` — script handles the
move internally, no YAML change needed beyond confirming the workspace
flags (`cargo clippy --workspace`, `cargo test --workspace`) still pass.

- [ ] **Step 4: Apply substitutions in `release.yml`**

Same as `ci.yml` — confirm `bash scripts/build-spa.sh` call works after
Task 7.

- [ ] **Step 5: Re-run the grep to confirm clean**

```bash
grep -nE 'crates/|(^|[^a-z])spa(/|:)|(^|[^a-z])mobile(/|:)|(^|[^a-z])website(/|:)|working-directory: (mobile|spa|website)' .github/workflows/*.yml
```

Expected: no output (any remaining match must be a deliberate string, not a path).

- [ ] **Step 6: Validate YAML syntax**

```bash
for f in .github/workflows/*.yml; do python3 -c "import yaml; yaml.safe_load(open('$f'))" && echo "OK $f"; done
```

Expected: every file prints `OK`.

- [ ] **Step 7: Commit**

```bash
git add .github/
git commit -m "chore(repo-split): update GitHub Actions to new paths"
```

---

### Task 9: Update top-level documentation

**Files:**
- Modify: `CLAUDE.md`
- Modify: `CONTEXT.md`
- Modify: `README.md`
- Modify: `PROJECT.md` (if it references paths)

- [ ] **Step 1: List references**

```bash
grep -nE 'crates/|(^|[^a-z\`])spa(/|\b)|(^|[^a-z\`])mobile(/|\b)|(^|[^a-z\`])website(/|\b)' CLAUDE.md CONTEXT.md README.md PROJECT.md PROJECT.MD 2>/dev/null
```

- [ ] **Step 2: Update `CLAUDE.md`**

Known match (line ~88):

```
Whenever you modify anything under `mobile/` or `crates/mobile-ffi/`, redeploy
```

Replace with:

```
Whenever you modify anything under `clients/android/` or `clients/mobile-ffi/`, redeploy
```

Scan the whole file for any other path mentions in the "Full functional
parity" or "Mobile" sections and update accordingly.

- [ ] **Step 3: Update `README.md`**

Apply the same substitution table from Task 7 Step 2 to any path mentioned
as Markdown code (``` `crates/foo` ```) or in shell snippets.

- [ ] **Step 4: Update `CONTEXT.md`**

Read it, find any path references, update them.

- [ ] **Step 5: Re-grep to confirm clean**

```bash
grep -nE 'crates/|(^|[^a-z\`])spa(/|\b)|(^|[^a-z\`])mobile(/|\b)|(^|[^a-z\`])website(/|\b)' CLAUDE.md CONTEXT.md README.md PROJECT.md PROJECT.MD 2>/dev/null
```

Expected: only matches inside prose where the word legitimately refers to
the concept (not a path). Sanity-check each.

- [ ] **Step 6: Commit**

```bash
git add CLAUDE.md CONTEXT.md README.md PROJECT.md PROJECT.MD 2>/dev/null
git commit -m "chore(repo-split): update top-level docs to new paths"
```

---

### Task 10: Full verification pass

**Files:** none (read-only)

- [ ] **Step 1: Re-baseline cargo build/test**

Run: `cargo build --workspace --all-targets 2>&1 | tee /tmp/post-build.log`
Expected: same outcome as baseline.

Run: `cargo test --workspace --no-fail-fast 2>&1 | tee /tmp/post-test.log`
Expected: identical pass/fail counts to `/tmp/baseline-test.log`.

- [ ] **Step 2: Confirm clippy still passes**

Run: `cargo clippy --workspace -- -D warnings`
Expected: clean.

- [ ] **Step 3: Re-build SPA**

```bash
bash scripts/build-spa.sh
```

Expected: succeeds, populates `clients/web/dist/`.

- [ ] **Step 4: Re-build Flutter APK**

```bash
cd clients/android
flutter clean
flutter pub get
flutter build apk --debug
cd -
```

Expected: APK produced.

- [ ] **Step 5: Run `cargo metadata` diff**

```bash
cargo metadata --format-version 1 --no-deps | jq -r '.packages[] | "\(.name) \(.targets | map(.name) | join(","))"' | sort > /tmp/final-packages.txt
diff /tmp/baseline-packages.txt /tmp/final-packages.txt
```

Expected: no diff. If different, investigate before opening the PR.

- [ ] **Step 6: Confirm git status is clean**

Run: `git status`
Expected: working tree clean (everything committed across Tasks 3–9).

---

### Task 11: Open the PR

**Files:** none

- [ ] **Step 1: Push the branch**

```bash
git push -u origin chore/repo-split
```

- [ ] **Step 2: Open the PR**

```bash
gh pr create --title "chore: split repo into shared/server/clients (Phase A)" --body "$(cat <<'EOF'
## Summary
- Move every crate and non-Rust client into the new top-level layout: `shared/`, `server/`, `clients/`.
- No semantic change: `cargo test --workspace`, `cargo clippy --workspace -- -D warnings`, SPA build, and Flutter debug APK build all pass identically to baseline.
- Path-only updates in `scripts/**`, `.github/workflows/**`, `CLAUDE.md`, `CONTEXT.md`, `README.md`.

Implements Phase A of `docs/superpowers/specs/2026-05-19-split-server-clients-mcp-design.md`.

## Known boundary violation (intentional)
`clients/jot-cli` still depends on `server/api` because the current `jot` binary embeds the HTTP server. This is resolved in Phase B (extract `shared/jot-protocol`) and Phase C (extract `server/jot-server` binary).

## Test plan
- [ ] `cargo build --workspace --all-targets` succeeds locally and in CI.
- [ ] `cargo test --workspace --no-fail-fast` matches pre-move counts.
- [ ] `cargo clippy --workspace -- -D warnings` clean.
- [ ] `bash scripts/build-spa.sh` produces `clients/web/dist/`.
- [ ] `cd clients/android && flutter build apk --debug` produces APK.
- [ ] `android-debug.yml` GHA workflow green on this branch.

🤖 Generated with [Claude Code](https://claude.com/claude-code)
EOF
)"
```

- [ ] **Step 3: Watch CI**

Wait for the three workflows (`ci.yml`, `android-debug.yml`,
`release.yml` if triggered) to go green. If anything fails, investigate the
exact failure — it is almost certainly a path reference missed in Tasks 7
or 8. Fix on the branch, push, repeat.

- [ ] **Step 4: Self-merge or request review per project convention**

When CI is green, merge the PR (squash recommended to keep the file-move
commits collapsed) and delete the branch.
