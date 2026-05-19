# Block Types Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add Notion-style typed blocks (bullet, h1/h2/h3, todo, quote, code, divider) with auto-conversion on typing, smart paste split, and a ⠿ drag handle replacing the structural •.

**Architecture:** Block type is stored server-side in the existing `block_type TEXT` column. The SPA renders each type with a dedicated CSS class via `data-type` on `.block-row`. A new `autoConvert.ts` detects markdown triggers on input and patches type + content. A new `paste.ts` handles multi-line smart split.

**Tech Stack:** Preact 10 + signals (SPA), Rust/Axum (API — no change needed), Clap (CLI).

---

## File map

| File | Action | Responsibility |
|---|---|---|
| `spa/src/style.css` | Modify | Handle styles, per-type CSS |
| `spa/src/api.ts` | Modify | Widen `BlockDto.block_type` union |
| `spa/src/i18n/en.ts` | Modify | New block type labels |
| `spa/src/i18n/fr.ts` | Modify | New block type labels (FR) |
| `spa/src/components/SlashMenu.tsx` | Modify | Add bullet, split heading → h1/h2/h3 |
| `spa/src/components/BlockEditor.tsx` | Modify | Handle, type marker, onInput, onPaste, onKeyDown, todo toggle |
| `spa/src/blocks/autoConvert.ts` | Create | Markdown trigger detection + conversion |
| `spa/src/blocks/paste.ts` | Create | Smart paste split logic |
| `spa/src/blocks/keymap.ts` | Modify | Enter/Backspace per type, newBlockBelow type continuation |
| `crates/cli/src/commands/block.rs` | Modify | Add `type` subcommand, `--type` filter on list |

---

## Task 1: CSS — handle and per-type styles

**Files:**
- Modify: `spa/src/style.css`

- [ ] **Step 1: Replace `.block-bullet` selectors with `.block-handle`**

In `spa/src/style.css`, replace every occurrence of `.block-bullet` with `.block-handle`:

```css
/* was: .block-bullet */
.block-handle {
  position: relative;
  color: var(--muted, #888);
  cursor: grab;
  user-select: none;
  padding-top: 4px;
  opacity: 0;
  transition: opacity 0.15s;
  font-size: 0.85em;
  width: 16px;
  text-align: center;
  flex-shrink: 0;
}
.block-row:hover > .block-line > .block-handle,
.block-row.active > .block-line > .block-handle {
  opacity: 1;
}
.block-handle.drop-target {
  background: var(--accent, #4af);
  color: #fff;
  border-radius: 3px;
}
.block-row.multi-selected > .block-line > .block-handle { color: var(--accent, #4af); }

/* comment count badge stays on handle */
.block-handle.has-comments::after {
  content: attr(data-comment-count);
  position: absolute;
  top: -4px; right: -8px;
  background: var(--accent, #4af);
  color: #fff;
  font-size: 0.6em;
  font-weight: 700;
  border-radius: 8px;
  padding: 1px 5px;
  pointer-events: none;
  line-height: 1.2;
}
```

- [ ] **Step 2: Add `.block-type-marker` and per-type styles**

Append to `spa/src/style.css`:

```css
/* Type marker (bullet, checkbox) — sibling of .block-handle and .block-content */
.block-type-marker {
  flex-shrink: 0;
  padding-top: 3px;
  user-select: none;
  min-width: 18px;
  text-align: center;
}

/* --- Per-type rendering via data-type on .block-row --- */

/* bullet */
.block-row[data-type="bullet"] > .block-line > .block-type-marker::before { content: "•"; color: var(--muted, #888); }

/* headings */
.block-row[data-type="h1"] > .block-line > .block-content { font-size: 1.8em; font-weight: 700; line-height: 1.2; }
.block-row[data-type="h2"] > .block-line > .block-content { font-size: 1.4em; font-weight: 600; line-height: 1.25; }
.block-row[data-type="h3"] > .block-line > .block-content { font-size: 1.1em; font-weight: 600; }

/* todo */
.block-row[data-type="todo"] > .block-line > .block-type-marker,
.block-row[data-type="todo_done"] > .block-line > .block-type-marker {
  cursor: pointer;
  font-size: 1.1em;
}
.block-row[data-type="todo"] > .block-line > .block-type-marker::before { content: "☐"; }
.block-row[data-type="todo_done"] > .block-line > .block-type-marker::before { content: "☑"; color: var(--accent, #4af); }
.block-row[data-type="todo_done"] > .block-line > .block-content { text-decoration: line-through; opacity: 0.6; }

/* quote */
.block-row[data-type="quote"] > .block-line {
  border-left: 3px solid var(--muted, #888);
  padding-left: 12px;
  margin-left: 4px;
}
.block-row[data-type="quote"] > .block-line > .block-content { font-style: italic; }

/* code */
.block-row[data-type="code"] > .block-line > .block-content {
  font-family: monospace;
  background: rgba(255,255,255,0.05);
  border-radius: 4px;
  padding: 6px 10px;
  font-size: 0.92em;
  white-space: pre;
}

/* divider */
.block-row[data-type="divider"] > .block-line > .block-content {
  display: none;
}
.block-row[data-type="divider"] > .block-line::after {
  content: "";
  display: block;
  flex: 1;
  height: 1px;
  background: rgba(255,255,255,0.12);
  margin: 8px 0;
}
```

- [ ] **Step 3: Build and verify no errors**

```bash
cd /home/jacques/Documents/DEV/Perso/jot/spa && npm run build 2>&1 | tail -5
```
Expected: `✓ built in ...ms` with no errors.

- [ ] **Step 4: Commit**

```bash
git add spa/src/style.css
git commit -m "style: block handle + per-type CSS (bullet, heading, todo, quote, code, divider)"
```

---

## Task 2: TypeScript types + i18n + SlashMenu

**Files:**
- Modify: `spa/src/api.ts` (line 519)
- Modify: `spa/src/i18n/en.ts`, `spa/src/i18n/fr.ts`
- Modify: `spa/src/components/SlashMenu.tsx`

- [ ] **Step 1: Widen `BlockDto.block_type` union in `spa/src/api.ts`**

Find line 519 and replace:
```ts
// old:
block_type: "text" | "heading" | "todo" | "quote" | "code" | "embed" | "divider";

// new:
block_type: "text" | "bullet" | "h1" | "h2" | "h3" | "todo" | "todo_done" | "quote" | "code" | "divider" | "embed" | "heading";
```
(`heading` and `embed` kept for backwards compatibility with existing data.)

- [ ] **Step 2: Update i18n labels in `spa/src/i18n/en.ts`**

Find and replace the `block.type.*` section:
```ts
// old:
"block.type.text": "Text",
"block.type.heading": "Heading",
"block.type.todo": "Todo",
"block.type.quote": "Quote",
"block.type.code": "Code block",
"block.type.divider": "Divider",

// new:
"block.type.text": "Text",
"block.type.bullet": "Bullet list",
"block.type.h1": "Heading 1",
"block.type.h2": "Heading 2",
"block.type.h3": "Heading 3",
"block.type.heading": "Heading",
"block.type.todo": "To-do",
"block.type.todo_done": "To-do (done)",
"block.type.quote": "Quote",
"block.type.code": "Code block",
"block.type.divider": "Divider",
```

- [ ] **Step 3: Update `spa/src/i18n/fr.ts` similarly**

```ts
"block.type.bullet": "Liste à puces",
"block.type.h1": "Titre 1",
"block.type.h2": "Titre 2",
"block.type.h3": "Titre 3",
"block.type.todo_done": "Tâche (faite)",
```
(Add these alongside existing entries; keep `heading`, `todo`, `quote`, `code`, `divider`, `text` unchanged.)

- [ ] **Step 4: Update `spa/src/components/SlashMenu.tsx`**

Replace the full file content:
```tsx
import { useEffect, useRef, useState } from "preact/hooks";
import { t } from "../i18n";

export type SlashId =
  | "text" | "bullet"
  | "h1" | "h2" | "h3"
  | "todo" | "quote" | "code" | "divider";

export interface SlashItem { id: SlashId; }

interface Props {
  onPick: (id: SlashId) => void;
  onClose: () => void;
}

const ITEMS: SlashItem[] = [
  { id: "bullet" },
  { id: "h1" },
  { id: "h2" },
  { id: "h3" },
  { id: "todo" },
  { id: "quote" },
  { id: "code" },
  { id: "divider" },
  { id: "text" },
];

export function SlashMenu({ onPick, onClose }: Props) {
  const [active, setActive] = useState(0);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "ArrowDown") { e.preventDefault(); setActive(a => (a + 1) % ITEMS.length); }
      else if (e.key === "ArrowUp") { e.preventDefault(); setActive(a => (a - 1 + ITEMS.length) % ITEMS.length); }
      else if (e.key === "Enter") { e.preventDefault(); onPick(ITEMS[active].id); }
      else if (e.key === "Escape") { e.preventDefault(); onClose(); }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [active]);

  return (
    <div class="slash-menu" ref={ref}>
      {ITEMS.map((it, i) => (
        <button
          class={i === active ? "active" : ""}
          onMouseEnter={() => setActive(i)}
          onClick={() => onPick(it.id)}
          key={it.id}
        >
          {t(`block.type.${it.id}`)}
        </button>
      ))}
    </div>
  );
}
```

- [ ] **Step 5: Build**

```bash
cd /home/jacques/Documents/DEV/Perso/jot/spa && npm run build 2>&1 | tail -5
```
Expected: `✓ built in ...ms`.

- [ ] **Step 6: Commit**

```bash
git add spa/src/api.ts spa/src/i18n/en.ts spa/src/i18n/fr.ts spa/src/components/SlashMenu.tsx
git commit -m "feat: block type enum — bullet, h1/h2/h3, todo_done; update SlashMenu"
```

---

## Task 3: BlockEditor — handle, type marker, data-type

**Files:**
- Modify: `spa/src/components/BlockEditor.tsx`

The structural changes: rename `block-bullet` → `block-handle` in all JSX and selectors, add `data-type`, add `.block-type-marker` span, update `tryFocus` querySelector.

- [ ] **Step 1: Update `tryFocus` querySelector (line ~93)**

Find:
```ts
const bullet = document.querySelector(`.block-bullet[data-id="${CSS.escape(pendingFocus)}"]`);
const content = bullet?.parentElement?.querySelector(".block-content") as HTMLElement | null;
```
Replace with:
```ts
const handle = document.querySelector(`.block-handle[data-id="${CSS.escape(pendingFocus)}"]`);
const content = handle?.parentElement?.querySelector(".block-content") as HTMLElement | null;
```

- [ ] **Step 2: Update slash trigger querySelector (line ~314)**

Find:
```ts
const bullet = row?.querySelector(".block-bullet") as HTMLElement | null;
const id = bullet?.getAttribute("data-id");
```
Replace with:
```ts
const handle = row?.querySelector(".block-handle") as HTMLElement | null;
const id = handle?.getAttribute("data-id");
```

- [ ] **Step 3: Update the block-bullet querySelector used for flash-highlight (line ~482)**

Find:
```ts
const el = document.querySelector(`.block-bullet[data-id="${CSS.escape(blockId)}"]`)?.parentElement?.querySelector(".block-content") as HTMLElement | null;
```
Replace with:
```ts
const el = document.querySelector(`.block-handle[data-id="${CSS.escape(blockId)}"]`)?.parentElement?.querySelector(".block-content") as HTMLElement | null;
```

- [ ] **Step 4: Add `typePickerFor` state near the other useState declarations**

After `const [slashFor, setSlashFor] = useState<string | null>(null);`, add:
```ts
const [typePickerFor, setTypePickerFor] = useState<string | null>(null);
```

- [ ] **Step 5: Rewrite `renderNode` — handle, type marker, data-type**

Find the entire `<span class={\`block-bullet ...` element (lines ~371–398) and replace with:

```tsx
<span
  class={`block-handle ${commentCounts[n.id] ? "has-comments" : ""}`}
  data-id={n.id}
  data-comment-count={commentCounts[n.id] ?? ""}
  draggable
  onDblClick={(e) => { e.preventDefault(); setTypePickerFor(n.id); }}
  onClick={(e) => onBulletClick(e as MouseEvent, n.id)}
  onContextMenu={(e) => {
    e.preventDefault();
    setBulletMenu({ blockId: n.id, x: (e as MouseEvent).clientX, y: (e as MouseEvent).clientY });
  }}
  onDragStart={(e) => {
    (e as DragEvent).dataTransfer!.setData("text/block-id", n.id);
  }}
  onDragOver={(e) => {
    e.preventDefault();
    (e.currentTarget as HTMLElement).classList.add("drop-target");
  }}
  onDragLeave={(e) => (e.currentTarget as HTMLElement).classList.remove("drop-target")}
  onDrop={async (e) => {
    e.preventDefault();
    (e.currentTarget as HTMLElement).classList.remove("drop-target");
    const draggedId = (e as DragEvent).dataTransfer!.getData("text/block-id");
    if (!draggedId || draggedId === n.id) return;
    try {
      await withSaving(() => keymap.moveBlockTo(ctx(), draggedId, n.parent_block_id, n.position + 0.5));
    } catch (err) { console.warn("move failed", err); }
  }}
>⠿</span>
<span
  class="block-type-marker"
  onClick={async () => {
    if (n.block_type === "todo") await withSaving(() => keymap.changeType(ctx(), n.id, "todo_done"));
    else if (n.block_type === "todo_done") await withSaving(() => keymap.changeType(ctx(), n.id, "todo"));
  }}
/>
```

- [ ] **Step 6: Add `data-type` to `.block-row` and `data-type` to `.block-line`**

Find:
```tsx
<div
  class={`block-row ${active === n.id ? "active" : ""} ${selected.has(n.id) ? "multi-selected" : ""}`}
  key={n.id}
>
```
Replace with:
```tsx
<div
  class={`block-row ${active === n.id ? "active" : ""} ${selected.has(n.id) ? "multi-selected" : ""}`}
  data-type={n.block_type}
  key={n.id}
>
```

- [ ] **Step 7: Render type picker for handle double-click**

Find where `<SlashMenu` is rendered (around line 544) and add a second SlashMenu just before or after it for the type picker:

```tsx
{typePickerFor && (
  <SlashMenu
    onPick={async (id) => {
      await withSaving(() => keymap.changeType(ctx(), typePickerFor, id));
      setTypePickerFor(null);
    }}
    onClose={() => setTypePickerFor(null)}
  />
)}
```

- [ ] **Step 8: Build**

```bash
cd /home/jacques/Documents/DEV/Perso/jot/spa && npm run build 2>&1 | tail -5
```
Expected: `✓ built in ...ms`.

- [ ] **Step 9: Commit**

```bash
git add spa/src/components/BlockEditor.tsx
git commit -m "feat(spa): block-handle replaces block-bullet, data-type, type-marker, todo toggle"
```

---

## Task 4: Auto-conversion module (onInput)

**Files:**
- Create: `spa/src/blocks/autoConvert.ts`
- Modify: `spa/src/components/BlockEditor.tsx`

- [ ] **Step 1: Create `spa/src/blocks/autoConvert.ts`**

```ts
import * as api from "../api";
import { encryptBlock } from "./crypto";

interface ConversionResult {
  type: string;
  content: string;
}

const TRIGGERS: Array<[RegExp, string]> = [
  [/^### /, "h3"],
  [/^## /, "h2"],
  [/^# /, "h1"],
  [/^\* /, "bullet"],
  [/^- /, "bullet"],
  [/^\[ \] /, "todo"],
  [/^> /, "quote"],
];

/** Detect if `text` starts with a markdown trigger. Returns the new type and stripped content, or null. */
export function detectTrigger(text: string): ConversionResult | null {
  for (const [re, type] of TRIGGERS) {
    const m = text.match(re);
    if (m) return { type, content: text.slice(m[0].length) };
  }
  return null;
}

/** Apply auto-conversion: patch block_type + content, update DOM, return true if converted. */
export async function applyAutoConvert(
  blockId: string,
  boardId: string,
  noteId: string,
  currentBlockType: string,
  text: string,
  contentEl: HTMLElement,
): Promise<boolean> {
  if (currentBlockType !== "text") return false;
  const result = detectTrigger(text);
  if (!result) return false;

  const ct = await encryptBlock(boardId, noteId, result.content);
  await api.patchBlock(blockId, { block_type: result.type, content_b64: ct });

  // Update DOM immediately so the user sees the change without waiting for refresh.
  contentEl.innerText = result.content;
  // Move caret to start of content.
  const sel = window.getSelection();
  if (sel) {
    const range = document.createRange();
    if (contentEl.firstChild) {
      range.setStart(contentEl.firstChild, 0);
    } else {
      range.setStart(contentEl, 0);
    }
    range.collapse(true);
    sel.removeAllRanges();
    sel.addRange(range);
  }
  return true;
}
```

- [ ] **Step 2: Integrate into `onInput` in `BlockEditor.tsx`**

At the top of the file, add import:
```ts
import { applyAutoConvert } from "../blocks/autoConvert";
```

In the `onInput` handler, after `setAutocomplete(null)` (end of handler), add before the closing `}`:
```ts
// Auto-convert markdown triggers (only for text blocks at head of content)
const cur2 = ctx().blocks.find(b => b.id === editingBlockId);
if (cur2 && cur2.block_type === "text") {
  applyAutoConvert(cur2.id, boardId, noteId, cur2.block_type, text, el)
    .then(converted => { if (converted) refresh(); })
    .catch(() => {});
}
```

- [ ] **Step 3: Build**

```bash
cd /home/jacques/Documents/DEV/Perso/jot/spa && npm run build 2>&1 | tail -5
```

- [ ] **Step 4: Commit**

```bash
git add spa/src/blocks/autoConvert.ts spa/src/components/BlockEditor.tsx
git commit -m "feat(spa): auto-convert markdown triggers on input (- , # , > , [ ] )"
```

---

## Task 5: Enter and Backspace behaviour per type

**Files:**
- Modify: `spa/src/blocks/keymap.ts`
- Modify: `spa/src/components/BlockEditor.tsx`

- [ ] **Step 1: Update `newBlockBelow` to continue or reset type**

In `spa/src/blocks/keymap.ts`, find `export async function newBlockBelow` and update it to accept the current block type and continue it (or exit):

```ts
const CONTINUING_TYPES = new Set(["bullet", "todo", "quote"]);

export async function newBlockBelow(ctx: KeymapCtx, currentText?: string, currentType?: string) {
  const cur = ctx.blocks[ctx.activeIdx];
  const parent_id = cur?.parent_block_id ?? null;
  const siblings = ctx.blocks.filter(b => b.parent_block_id === parent_id);
  const position = positionAfter(siblings, cur ?? null);

  const text = currentText ?? cur?.plaintext ?? "";
  const type = currentType ?? cur?.block_type ?? "text";

  // List prefix continuation (legacy text blocks with "- " prefix)
  const prefix = detectListPrefix(text);
  const isEmptyListItem = prefix && text.trimEnd() === prefix.trimEnd();

  // Type-based continuation
  const continueType = CONTINUING_TYPES.has(type) && text.trim() !== "" ? type : "text";
  const newContent = isEmptyListItem ? "" : (type === "text" ? prefix : "");
  const newType = isEmptyListItem ? "text" : continueType;

  const ct = await encryptBlock(ctx.boardId, ctx.noteId, newContent);
  const created = await api.createBlock(ctx.noteId, {
    parent_id, position, block_type: newType, content_b64: ct,
  });
  ctx.undoStack.push({
    label: "new block",
    undo: async () => { try { await api.deleteBlock(created.id); } catch {} await ctx.refresh(); },
    redo: async () => {
      const again = await api.createBlock(ctx.noteId, {
        parent_id, position, block_type: newType, content_b64: ct,
      });
      created.id = again.id;
      await ctx.refresh();
    },
  });
  await ctx.refresh();
  ctx.setActive(created.id);
}
```

- [ ] **Step 2: Update `onKeyDown` Enter handler for on-Enter conversion and code newline**

In `BlockEditor.tsx`, find the Enter handler block. Replace the entire `if (e.key === "Enter" && !e.shiftKey)` block with:

```ts
if (e.key === "Enter" && !e.shiftKey) {
  e.preventDefault();
  const target = e.target as HTMLElement;
  const sel = window.getSelection();
  const cur = ctx().blocks[ctx().activeIdx];
  const fullText = (target.isContentEditable ? target.innerText : (cur?.plaintext ?? "")).replace(/\n$/, "");
  const curType = cur?.block_type ?? "text";

  // On-Enter conversion: "---" → divider, "```" → code
  if (curType === "text" && (fullText === "---" || fullText === "```")) {
    const newType = fullText === "---" ? "divider" : "code";
    const ct = await encryptBlock(boardId, noteId, "");
    await withSaving(async () => {
      await api.patchBlock(cur!.id, { block_type: newType, content_b64: ct });
      await ctx().refresh();
    });
    return;
  }

  // Code block: Enter inserts newline within block, Shift+Enter already excluded above
  if (curType === "code") {
    document.execCommand("insertLineBreak");
    return;
  }

  // Split-at-caret: Notion/Logseq behaviour
  if (cur && target.isContentEditable && sel && sel.rangeCount > 0) {
    const caret = caretOffset(target, sel);
    const after = fullText.slice(caret);
    if (after.length > 0) {
      const before = fullText.slice(0, caret);
      await withSaving(() => keymap.splitBlockAtCaret(ctx(), cur, before, after));
      return;
    }
  }
  await withSaving(() => keymap.newBlockBelow(ctx(), fullText, curType));
}
```

- [ ] **Step 3: Update `Backspace` handler — convert empty typed block to text**

Find the Backspace handler:
```ts
else if (e.key === "Backspace") {
  const cur = ctx().blocks[ctx().activeIdx];
  if (cur && (e.target as HTMLElement).innerText.trim() === "") {
    e.preventDefault(); await withSaving(() => keymap.deleteActive(ctx()));
  }
}
```
Replace with:
```ts
else if (e.key === "Backspace") {
  const cur = ctx().blocks[ctx().activeIdx];
  if (cur && (e.target as HTMLElement).innerText.trim() === "") {
    e.preventDefault();
    const typedTypes = new Set(["bullet", "h1", "h2", "h3", "todo", "todo_done", "quote", "code"]);
    if (typedTypes.has(cur.block_type)) {
      // Exit type: convert to text instead of deleting
      await withSaving(async () => {
        await api.patchBlock(cur.id, { block_type: "text" });
        await ctx().refresh();
      });
    } else {
      await withSaving(() => keymap.deleteActive(ctx()));
    }
  }
}
```

- [ ] **Step 4: Pass `curType` to `newBlockBelow` call in onKeyDown (already done in Step 2)**

Verify the `newBlockBelow` call at the bottom of the Enter block passes `curType`:
```ts
await withSaving(() => keymap.newBlockBelow(ctx(), fullText, curType));
```

- [ ] **Step 5: Build**

```bash
cd /home/jacques/Documents/DEV/Perso/jot/spa && npm run build 2>&1 | tail -5
```

- [ ] **Step 6: Commit**

```bash
git add spa/src/blocks/keymap.ts spa/src/components/BlockEditor.tsx
git commit -m "feat(spa): Enter/Backspace per block type — continue bullet/todo/quote, exit on empty"
```

---

## Task 6: Smart paste

**Files:**
- Create: `spa/src/blocks/paste.ts`
- Modify: `spa/src/components/BlockEditor.tsx`

- [ ] **Step 1: Create `spa/src/blocks/paste.ts`**

```ts
export interface PasteLine {
  type: string;
  content: string;
}

const LINE_TRIGGERS: Array<[RegExp, string]> = [
  [/^### (.*)$/, "h3"],
  [/^## (.*)$/, "h2"],
  [/^# (.*)$/, "h1"],
  [/^\* (.*)$/, "bullet"],
  [/^- (.*)$/, "bullet"],
  [/^\[x\] (.*)$/, "todo_done"],
  [/^\[ \] (.*)$/, "todo"],
  [/^> (.*)$/, "quote"],
  [/^---$/, "divider"],
];

/** Parse a single line into a typed PasteLine. */
export function parseLine(line: string): PasteLine {
  for (const [re, type] of LINE_TRIGGERS) {
    const m = line.match(re);
    if (m) return { type, content: type === "divider" ? "" : (m[1] ?? "") };
  }
  return { type: "text", content: line };
}

/** Return true if line has a structured prefix. */
function isStructured(line: string): boolean {
  return parseLine(line).type !== "text";
}

/**
 * Decide whether to split pasted text into multiple blocks.
 * Rules:
 *  - Single line → no split (returns null)
 *  - Multi-line into non-empty block → no split (returns null)
 *  - Multi-line into empty block, 0 structured lines → no split (returns null, caller pastes as text)
 *  - Multi-line into empty block, ≥1 structured line → split (returns PasteLine[])
 */
export function shouldSplit(
  pastedText: string,
  blockIsEmpty: boolean,
): PasteLine[] | null {
  const lines = pastedText.split("\n").filter((l, i, arr) =>
    // drop trailing empty lines
    !(i === arr.length - 1 && l.trim() === "")
  );
  if (lines.length <= 1) return null;
  if (!blockIsEmpty) return null;
  const hasStructured = lines.some(isStructured);
  if (!hasStructured) return null;
  return lines.map(parseLine);
}
```

- [ ] **Step 2: Add `onPaste` handler in `BlockEditor.tsx`**

Add import at top:
```ts
import { shouldSplit } from "../blocks/paste";
```

Add the handler function inside the component (after `onBlur`):
```ts
const onPaste = async (e: ClipboardEvent) => {
  const target = e.target as HTMLElement;
  if (!target.isContentEditable) return;
  const text = e.clipboardData?.getData("text/plain") ?? "";
  if (!text) return;

  const cur = ctx().blocks[ctx().activeIdx];
  if (!cur) return;

  const blockIsEmpty = target.innerText.replace(/\n$/, "").trim() === "";
  const lines = shouldSplit(text, blockIsEmpty);
  if (!lines || lines.length === 0) return; // let browser handle normal paste

  e.preventDefault();

  await withSaving(async () => {
    // First line → update current block
    const first = lines[0];
    const firstCt = await encryptBlock(boardId, noteId, first.content);
    await api.patchBlock(cur.id, { block_type: first.type, content_b64: firstCt });

    // Remaining lines → create blocks in order
    let prevBlock = cur;
    const siblings = ctx().blocks.filter(b => b.parent_block_id === cur.parent_block_id);
    for (let i = 1; i < lines.length; i++) {
      const line = lines[i];
      const ct = await encryptBlock(boardId, noteId, line.content);
      const allSiblings = [...siblings];
      const pos = positionAfter(allSiblings, prevBlock);
      const created = await api.createBlock(noteId, {
        parent_id: cur.parent_block_id,
        position: pos,
        block_type: line.type,
        content_b64: ct,
      });
      // Use a fake BlockNode for positionAfter on next iteration
      prevBlock = { ...cur, id: created.id, position: pos, block_type: line.type, plaintext: line.content };
      siblings.push(prevBlock as any);
    }
    await ctx().refresh();
    ctx().setActive(prevBlock.id);
  });
};
```

- [ ] **Step 3: Add `onPaste={onPaste as any}` to the `.block-content` div**

Find:
```tsx
onKeyDown={onKeyDown as any}
onInput={(ev) => {
```
Add `onPaste` before `onKeyDown`:
```tsx
onPaste={onPaste as any}
onKeyDown={onKeyDown as any}
onInput={(ev) => {
```

- [ ] **Step 4: Import `positionAfter` in BlockEditor**

Add at top of file:
```ts
import { positionAfter } from "../blocks/tree";
```

- [ ] **Step 5: Build**

```bash
cd /home/jacques/Documents/DEV/Perso/jot/spa && npm run build 2>&1 | tail -5
```

- [ ] **Step 6: Commit**

```bash
git add spa/src/blocks/paste.ts spa/src/components/BlockEditor.tsx
git commit -m "feat(spa): smart paste — split structured multi-line content into typed blocks"
```

---

## Task 7: CLI — `jot block type` subcommand + list filter

**Files:**
- Modify: `crates/cli/src/commands/block.rs`

- [ ] **Step 1: Add `Type` variant to `BlockCmd` enum**

Find the `BlockCmd` enum and add after `Backlinks`:
```rust
/// Change the block_type of a block
Type {
    id: Uuid,
    /// New type: text, bullet, h1, h2, h3, todo, todo_done, quote, code, divider
    #[arg(value_name = "TYPE")]
    block_type: String,
},
```

Also add `--type` filter to the `List` variant:
```rust
List {
    #[arg(long)]
    note: Uuid,
    #[arg(long, default_value_t = false)]
    tree: bool,
    /// Filter by block_type (e.g. --type todo)
    #[arg(long, value_name = "TYPE")]
    r#type: Option<String>,
},
```

- [ ] **Step 2: Add `Type` and update `List` arms in `run()`**

In the `match cmd` block, find `BlockCmd::List { note, tree }` and replace with:
```rust
BlockCmd::List { note, tree, r#type } => {
    let blocks = client.list_blocks(note).await?;
    let filtered: Vec<_> = blocks
        .iter()
        .filter(|b| r#type.as_deref().map_or(true, |t| b.block_type.as_str() == t))
        .collect();
    if tree {
        print_tree_filtered(&filtered);
    } else {
        for b in &filtered {
            println!("{} [{}] pos={:.3}", b.id, b.block_type.as_str(), b.position);
        }
    }
}
```

Add the `Type` arm after `Backlinks`:
```rust
BlockCmd::Type { id, block_type } => {
    client.patch_block(id, Some(&block_type), None).await?;
    println!("Block {} → type={}", id, block_type);
}
```

- [ ] **Step 3: Add `print_tree_filtered` helper**

After the existing `print_tree` function, add:
```rust
fn print_tree_filtered(blocks: &[&jot_core::models::Block]) {
    let mut by_parent: HashMap<Option<Uuid>, Vec<&jot_core::models::Block>> = HashMap::new();
    for b in blocks {
        by_parent.entry(b.parent_block_id).or_default().push(*b);
    }
    for kids in by_parent.values_mut() {
        kids.sort_by(|a, b| {
            a.position.partial_cmp(&b.position).unwrap_or(std::cmp::Ordering::Equal)
        });
    }
    walk(&by_parent, None, 0);
}
```

- [ ] **Step 4: Build CLI**

```bash
cd /home/jacques/Documents/DEV/Perso/jot && cargo build -p jot-cli 2>&1 | grep -E "error|warning.*unused" | head -20
```
Expected: no errors.

- [ ] **Step 5: Quick smoke test**

```bash
# start server in background, then:
./target/debug/jot block list --note <any-uuid> --type todo
./target/debug/jot block type <any-uuid> bullet
```
Expected: both commands exit without error (404 or empty list is fine for dummy IDs).

- [ ] **Step 6: Commit**

```bash
git add crates/cli/src/commands/block.rs
git commit -m "feat(cli): jot block type <id> <type> + --type filter on block list"
```

---

## Self-review

**Spec coverage check:**

| Spec section | Task |
|---|---|
| Data model — new block_type values | Task 2 (api.ts union) |
| Content stored without prefix | Task 4 (autoConvert strips prefix) |
| No automatic migration | Not implemented (by design) |
| Visual — ⠿ handle replacing • | Task 3 |
| Visual — per-type CSS | Task 1 |
| Visual — double-click type picker | Task 3 (step 7) |
| Todo toggle on click | Task 3 (step 5) |
| Auto-conversion onInput | Task 4 |
| On-Enter conversion (--- , ```) | Task 5 |
| Enter per type (continue/exit) | Task 5 |
| Backspace empty typed block | Task 5 |
| Smart paste | Task 6 |
| API parity | Existing (no change needed) |
| CLI `jot block type` | Task 7 |
| CLI `jot block list --type` | Task 7 |
| SlashMenu — bullet + h1/h2/h3 | Task 2 |

**Confirmed: all spec sections covered.**
