import * as api from "../api";
import { encryptBlock } from "./crypto";
import { selectedNoteId } from "../selectedNote";

export interface ClickCtx {
  boardId: string;
  noteId: string;
}

export function makeClickHandler(ctx: ClickCtx) {
  return async (e: MouseEvent) => {
    const t = e.target as HTMLElement | null;
    if (!t) return;
    const page = t.closest(".page-link") as HTMLElement | null;
    const block = t.closest(".block-link") as HTMLElement | null;
    const tag = t.closest(".tag-link") as HTMLElement | null;
    if (page) {
      e.preventDefault();
      const nid = page.getAttribute("data-note-id");
      if (nid) {
        selectedNoteId.value = nid;
        return;
      }
      const title = page.getAttribute("data-title");
      if (!title) return;
      // Unresolved: create page
      try {
        const ct = await encryptBlock(ctx.boardId, ctx.noteId, title);
        const resp = await api.createPage({
          title_b64: ct, plaintext_title_lc: title.toLowerCase(),
        });
        selectedNoteId.value = resp.note_id;
      } catch (err) { console.warn("create page failed", err); }
    } else if (block) {
      e.preventDefault();
      const bid = block.getAttribute("data-block-id");
      if (!bid) return;
      try {
        const dto = await fetch(`/blocks/${bid}`, {
          headers: { Authorization: `Bearer ${localStorage.getItem("token") ?? ""}` },
        }).then(r => r.json());
        selectedNoteId.value = dto.note_id;
        setTimeout(() => {
          const el = document.querySelector(`.block-bullet[data-id="${CSS.escape(bid)}"]`);
          el?.scrollIntoView({ behavior: "smooth", block: "center" });
          el?.classList.add("flash-highlight");
          setTimeout(() => el?.classList.remove("flash-highlight"), 1500);
        }, 100);
      } catch (err) { console.warn("block navigate failed", err); }
    } else if (tag) {
      e.preventDefault();
      const t = tag.getAttribute("data-tag");
      if (t) location.hash = `#/tag/${encodeURIComponent(t)}`;
    }
  };
}
