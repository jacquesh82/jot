import * as api from "../api";
import { encryptBlock } from "./crypto";
import { selectedNoteId } from "../selectedNote";
import { applyLocalChange } from "./titleIndex";

export interface ClickCtx {
  boardId: string;
  noteId: string;
}

/** Create a new page with a correctly-encrypted title.
 *  Two-step because the title DEK depends on the new note's id + the auto-created
 *  Pages board id, neither of which the caller knows ahead of time.
 *  1) POST /pages with an empty title to learn (note_id, board_id).
 *  2) Encrypt the title with the freshly-known DEK and PATCH it. */
export async function createPageWithTitle(title: string): Promise<{ note_id: string; board_id: string }> {
  const resp = await api.createPage({
    title_b64: "",
    plaintext_title_lc: title.toLowerCase(),
  });
  try {
    const ct = await encryptBlock(resp.board_id, resp.note_id, title);
    await api.patchNoteTitle(resp.note_id, ct);
  } catch (e) {
    console.warn("title encrypt/patch failed, page exists with empty title", e);
  }
  applyLocalChange(resp.note_id, title, resp.board_id);
  return { note_id: resp.note_id, board_id: resp.board_id };
}

export function makeClickHandler(_ctx: ClickCtx) {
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
      try {
        const { note_id } = await createPageWithTitle(title);
        selectedNoteId.value = note_id;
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
      const tagName = tag.getAttribute("data-tag");
      if (tagName) location.hash = `#/tag/${encodeURIComponent(tagName)}`;
    }
  };
}
