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
    if (full.startsWith("!((")) {
      const id = full.slice(3, -2);
      out += `<span class="block-embed-mount" data-block-id="${esc(id)}"></span>`;
    } else if (full.startsWith("((")) {
      const id = full.slice(2, -2);
      out += `<a class="block-link" data-block-id="${esc(id)}" href="#">⛓</a>`;
    } else if (full.startsWith("[[")) {
      const title = full.slice(2, -2).trim();
      const noteId = lookupByTitle(title);
      if (noteId) {
        out += `<a class="page-link" data-note-id="${esc(noteId)}" href="#">${esc(title)}</a>`;
      } else {
        out += `<a class="page-link unresolved" data-title="${esc(title)}" href="#">${esc(title)}</a>`;
      }
    } else {
      // tag match — may include leading whitespace from regex group 4
      const leading = full[0] === "#" ? "" : full[0];
      const tag = full.replace(/^[^#]/, "").slice(1);
      out += esc(leading) + `<a class="tag-link" data-tag="${esc(tag)}" href="#">#${esc(tag)}</a>`;
    }
    last = idx + full.length;
  }
  out += esc(plaintext.slice(last));
  return out;
}
