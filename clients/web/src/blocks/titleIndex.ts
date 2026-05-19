import { signal } from "@preact/signals";
import * as api from "../api";
import { decryptBlock } from "./crypto";

export const titleIndexVersion = signal(0);

const index = new Map<string, string>();
const noteToTitle = new Map<string, string>();
const noteBoard = new Map<string, string>();

export function lookupByTitle(title: string): string | null {
  return index.get(title.trim().toLowerCase()) ?? null;
}

export function boardOf(noteId: string): string | null {
  return noteBoard.get(noteId) ?? null;
}

export function snapshot(): Map<string, string> {
  return new Map(index);
}

export async function loadAll(): Promise<void> {
  index.clear();
  noteToTitle.clear();
  noteBoard.clear();
  const rows = await api.fetchTitleRows();
  // rows arrive sorted DESC by updated_at, so the FIRST occurrence wins.
  for (const row of rows) {
    noteBoard.set(row.id, row.board_id);
    if (!row.title_b64) continue;
    try {
      const title = (await decryptBlock(row.board_id, row.id, row.title_b64)).trim();
      if (!title) continue;
      const lc = title.toLowerCase();
      if (!index.has(lc)) {
        index.set(lc, row.id);
        noteToTitle.set(row.id, lc);
      }
    } catch {
      // shared/unreadable
    }
  }
  titleIndexVersion.value++;
}

export function applyLocalChange(noteId: string, plaintextTitle: string | null, boardId?: string): void {
  if (boardId) noteBoard.set(noteId, boardId);
  const old = noteToTitle.get(noteId);
  if (old && index.get(old) === noteId) index.delete(old);
  noteToTitle.delete(noteId);
  if (plaintextTitle && plaintextTitle.trim()) {
    const lc = plaintextTitle.trim().toLowerCase();
    if (!index.has(lc)) {
      index.set(lc, noteId);
      noteToTitle.set(noteId, lc);
    }
  }
  titleIndexVersion.value++;
}

export function removeNote(noteId: string): void {
  const old = noteToTitle.get(noteId);
  if (old && index.get(old) === noteId) index.delete(old);
  noteToTitle.delete(noteId);
  noteBoard.delete(noteId);
  titleIndexVersion.value++;
}
