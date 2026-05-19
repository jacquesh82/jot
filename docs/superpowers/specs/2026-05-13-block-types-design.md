# Block Types — Design

**Status:** Approved — ready for implementation plan
**Date:** 2026-05-13
**Scope:** Notion-style typed blocks (bullet, heading, todo, quote, code, divider) with auto-conversion, smart paste, and hover drag handle.

---

## 1. Goals

- Replace plain-text `- ` prefixes with a proper `bullet` block type.
- Support all common block types: `bullet`, `h1`/`h2`/`h3`, `todo`/`todo_done`, `quote`, `code`, `divider`.
- Auto-convert on typing (markdown shortcuts) and on Enter (`---`, ` ``` `).
- Replace the structural `•` bullet with a hover `⠿` drag handle; each type renders its own marker.
- Smart paste: split multi-line structured content into typed blocks; paste prose inline.
- Full API / CLI / SPA parity.

## 2. Non-goals

- Block-level CRDT collaboration.
- Custom block types or plugins.
- Automatic migration of existing `- ` text content (manual conversion via handle).
- Syntax highlighting inside `code` blocks.

---

## 3. Data model

No schema change required. `block_type TEXT NOT NULL DEFAULT 'text'` already exists.

New accepted values:

| Value | Description |
|---|---|
| `text` | Plain paragraph (default) |
| `bullet` | Bulleted list item |
| `h1` | Heading level 1 |
| `h2` | Heading level 2 |
| `h3` | Heading level 3 |
| `todo` | Unchecked task |
| `todo_done` | Checked task |
| `quote` | Block quote |
| `code` | Code block |
| `divider` | Horizontal rule (no content) |

**Content convention:** stored WITHOUT the markdown prefix. The type carries the structural meaning.
- `- item` → `block_type=bullet`, `content=item`
- `# Title` → `block_type=h1`, `content=Title`
- `[ ] task` → `block_type=todo`, `content=task`

**No automatic migration** of existing blocks with `- ` raw text. Users convert manually via the handle double-click.

---

## 4. Visual rendering

### 4.1 Structure change

```html
<!-- Before -->
<div class="block-row">
  <span class="block-bullet" data-id="…">•</span>
  <div class="block-content">…</div>
</div>

<!-- After -->
<div class="block-row" data-type="bullet">
  <span class="block-handle" data-id="…">⠿</span>
  <span class="block-type-marker"></span>
  <div class="block-content">…</div>
</div>
```

### 4.2 Per-type rendering

| Type | Marker | Content style |
|---|---|---|
| `text` | — | Normal |
| `bullet` | `•` | Normal |
| `h1` | — | 1.8em bold |
| `h2` | — | 1.4em bold |
| `h3` | — | 1.1em bold |
| `todo` | `☐` (clickable) | Normal |
| `todo_done` | `☑` (clickable) | Strikethrough, 60% opacity |
| `quote` | Left border 3px | Italic, padding-left |
| `code` | — | Monospace, dark background |
| `divider` | `<hr>` | No content |

### 4.3 Drag handle

- `.block-handle` replaces `.block-bullet` (including `data-id` attribute used by `tryFocus`).
- `opacity: 0` by default, `opacity: 1` on `.block-row:hover`.
- Single click + drag → reorder (existing behaviour).
- **Double-click → type picker** (reuses `SlashMenu` component, positioned near the handle).

### 4.4 Todo toggle

Clicking `☐`/`☑` calls `changeType(todo ↔ todo_done)`. No contentEditable involved.

### 4.5 Edit mode

When a block is active (contentEditable), the raw plaintext (without prefix) is shown. The type marker remains visible as a sibling element.

---

## 5. Auto-conversion

### 5.1 Immediate (onInput) — fires when block is of type `text`

| Typed prefix | → Type | Stripped prefix |
|---|---|---|
| `- ` or `* ` | `bullet` | `- ` / `* ` |
| `# ` | `h1` | `# ` |
| `## ` | `h2` | `## ` |
| `### ` | `h3` | `### ` |
| `[ ] ` | `todo` | `[ ] ` |
| `> ` | `quote` | `> ` |

Sequence:
1. Detect trigger in contentEditable text.
2. Strip prefix from DOM.
3. `PATCH block_type` + `PATCH content` (combined or sequential).
4. Focus block at position 0.

### 5.2 On Enter — ambiguous triggers confirmed by Enter

| Block text | → Type |
|---|---|
| `---` | `divider` (content cleared) |
| ` ``` ` | `code` |

---

## 6. Enter behaviour per type

| Current type | Enter (non-empty block) | Enter (empty block) |
|---|---|---|
| `text` | New `text` block | New `text` block |
| `bullet` | New `bullet` block | Convert to `text` (exit list) |
| `todo` / `todo_done` | New `todo` block | Convert to `text` |
| `h1` / `h2` / `h3` | New `text` block | New `text` block |
| `quote` | New `quote` block | Convert to `text` |
| `code` | `\n` within block | Shift+Enter → new `text` block |
| `divider` | New `text` block | New `text` block |

**Backspace on empty typed block** → convert to `text` instead of deleting the block.

---

## 7. Smart paste

Intercepted via `onPaste` on `.block-content`.

### 7.1 Decision matrix

| Paste target | Content | Action |
|---|---|---|
| Any block | Single line | Inline insert, no split |
| Non-empty block | Multi-line | Inline insert, no split |
| Empty block | Multi-line, 0 structured lines | Single `text` block |
| Empty block | Multi-line, ≥1 structured line | Split into typed blocks |

A line is **structured** if it starts with: `- `, `* `, `# `, `## `, `### `, `[ ] `, `[x] `, `> `, or is exactly `---`.

### 7.2 Type detection per line

| Line prefix | Type | Stripped content |
|---|---|---|
| `- text` or `* text` | `bullet` | `text` |
| `# text` | `h1` | `text` |
| `## text` | `h2` | `text` |
| `### text` | `h3` | `text` |
| `[ ] text` | `todo` | `text` |
| `[x] text` | `todo_done` | `text` |
| `> text` | `quote` | `text` |
| `---` | `divider` | `` |
| other | `text` | line as-is |

### 7.3 Split algorithm

1. `pastedText.split('\n')`, filter trailing empty lines.
2. First line → update current block (type + content via PATCH).
3. Lines 2..N → `createBlock` in sequence using `positionAfter`.
4. Focus last created block.

---

## 8. API / CLI / SPA parity

### API
No schema change. `POST /blocks` and `PATCH /blocks/:id` already accept `block_type`.
New values documented. Todo toggle uses existing `PATCH /blocks/:id` with `block_type`.

### CLI
```bash
jot block type <id> <type>     # change block type
jot add --type bullet "item"   # create typed block
jot list --type todo           # filter by type
```

### SPA
All sections above.

---

## 9. SlashMenu update

Add `bullet` to existing items. Rename `heading` → `h1`/`h2`/`h3` (3 separate entries). Update `SlashId` type and `ITEMS` array.
