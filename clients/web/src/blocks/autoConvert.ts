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

/** Apply auto-conversion: patch block_type + content, update DOM.
 *  Returns the new block type string if converted, null otherwise.
 *  Does NOT call refresh() — caller must update data-type on the DOM. */
export async function applyAutoConvert(
  blockId: string,
  boardId: string,
  noteId: string,
  currentBlockType: string,
  text: string,
  contentEl: HTMLElement,
): Promise<string | null> {
  if (currentBlockType !== "text") return null;
  const result = detectTrigger(text);
  if (!result) return null;

  // Strip prefix from DOM immediately (synchronous) so subsequent keystrokes
  // land in the already-cleared content area and aren't lost.
  contentEl.innerText = result.content;
  const sel = window.getSelection();
  if (sel) {
    const range = document.createRange();
    const node = contentEl.firstChild ?? contentEl;
    range.setStart(node, 0);
    range.collapse(true);
    sel.removeAllRanges();
    sel.addRange(range);
  }

  // Persist type + content to the API (async, happens after DOM is already clean).
  const ct = await encryptBlock(boardId, noteId, result.content);
  await api.patchBlock(blockId, { block_type: result.type, content_b64: ct });

  return result.type;
}
