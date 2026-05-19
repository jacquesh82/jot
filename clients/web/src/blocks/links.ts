export type TargetKind = "note" | "block" | "tag";
export type LinkKind = "page_ref" | "page_ref_unresolved" | "block_ref" | "block_embed" | "tag";

export interface ExtractedLink {
  target_kind: TargetKind;
  target_id: string;
  link_kind: LinkKind;
}

const RE_PAGE  = /\[\[([^\]\n]+?)\]\]/g;
const RE_EMBED = /!\(\(([0-9a-fA-F-]{36})\)\)/g;
const RE_BLOCK = /\(\(([0-9a-fA-F-]{36})\)\)/g;
const RE_TAG   = /(?:^|\s)#([A-Za-z0-9_\-]+)/g;

export function extractLinks(
  markdown: string,
  titleToId: Map<string, string>,
): ExtractedLink[] {
  const out: ExtractedLink[] = [];

  // Embeds first so plain block refs can dedupe.
  for (const m of markdown.matchAll(RE_EMBED)) {
    out.push({ target_kind: "block", target_id: m[1], link_kind: "block_embed" });
  }
  for (const m of markdown.matchAll(RE_BLOCK)) {
    const id = m[1];
    if (out.some(l => l.link_kind === "block_embed" && l.target_id === id)) continue;
    out.push({ target_kind: "block", target_id: id, link_kind: "block_ref" });
  }
  for (const m of markdown.matchAll(RE_PAGE)) {
    const title = m[1].trim();
    const lcTitle = title.toLowerCase();
    const noteId = titleToId.get(lcTitle);
    if (noteId) {
      out.push({ target_kind: "note", target_id: noteId, link_kind: "page_ref" });
    } else {
      out.push({ target_kind: "note", target_id: lcTitle, link_kind: "page_ref_unresolved" });
    }
  }
  for (const m of markdown.matchAll(RE_TAG)) {
    out.push({ target_kind: "tag", target_id: m[1], link_kind: "tag" });
  }
  return out;
}
