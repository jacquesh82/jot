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

/** Detect if `text` starts with a markdown trigger. Returns new type and stripped content, or null. */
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
