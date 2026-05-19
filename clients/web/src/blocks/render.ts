import { lookupByTitle } from "./titleIndex";

const RE = /(!\(\([0-9a-fA-F-]{36}\)\))|(\(\([0-9a-fA-F-]{36}\)\))|(\[\[[^\]\n]+?\]\])|((?:^|\s)#[A-Za-z0-9_\-]+)/g;

const esc = (s: string) => s.replace(/[&<>]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" }[c]!));

export function renderBlockHtml(plaintext: string): string {
  let out = "";
  let last = 0;
  for (const m of plaintext.matchAll(RE)) {
    const idx = m.index!;
    out += esc(plaintext.slice(last, idx));
    const full = m[0];
    // We use <span> rather than <a> for in-block links: <a href="#"> is focusable
    // and the focus event bubbles to .block-content's onFocus, which would flip the
    // block into edit mode and replace the rendered link with raw plaintext. A span
    // with role=link keeps a11y semantics without stealing focus.
    if (full.startsWith("!((")) {
      const id = full.slice(3, -2);
      out += `<span class="block-embed-mount" data-block-id="${esc(id)}"></span>`;
    } else if (full.startsWith("((")) {
      const id = full.slice(2, -2);
      out += `<span class="block-link" role="link" data-block-id="${esc(id)}">⛓</span>`;
    } else if (full.startsWith("[[")) {
      const title = full.slice(2, -2).trim();
      const noteId = lookupByTitle(title);
      if (noteId) {
        out += `<span class="page-link" role="link" data-note-id="${esc(noteId)}">${esc(title)}</span>`;
      } else {
        out += `<span class="page-link unresolved" role="link" data-title="${esc(title)}">${esc(title)}</span>`;
      }
    } else {
      const leading = full[0] === "#" ? "" : full[0];
      const tag = full.replace(/^[^#]/, "").slice(1);
      out += esc(leading) + `<span class="tag-link" role="link" data-tag="${esc(tag)}">#${esc(tag)}</span>`;
    }
    last = idx + full.length;
  }
  out += esc(plaintext.slice(last));
  return out;
}
