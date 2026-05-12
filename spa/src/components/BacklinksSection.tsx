import { useEffect, useState } from "preact/hooks";
import * as api from "../api";
import { decryptBlock } from "../blocks/crypto";
import { boardOf } from "../blocks/titleIndex";
import { selectedNoteId } from "../selectedNote";
import { t } from "../i18n";

interface Props { noteId: string }
interface Entry { block_id: string; source_note_id: string; plaintext: string; }

export function BacklinksSection({ noteId }: Props) {
  const [entries, setEntries] = useState<Entry[]>([]);
  const [open, setOpen] = useState(true);

  useEffect(() => {
    (async () => {
      try {
        const rows = await api.noteBacklinks(noteId);
        const out: Entry[] = [];
        for (const r of rows) {
          try {
            const blockResp = await fetch(`/blocks/${r.source_block_id}`, {
              headers: { Authorization: `Bearer ${localStorage.getItem("token") ?? ""}` },
            }).then(x => x.json());
            const board = boardOf(r.source_note_id) ?? "";
            const text = board ? await decryptBlock(board, r.source_note_id, blockResp.content) : "(unreadable)";
            out.push({ block_id: r.source_block_id, source_note_id: r.source_note_id, plaintext: text });
          } catch { /* skip unreadable */ }
        }
        setEntries(out);
      } catch (e) { console.warn("backlinks fetch failed", e); }
    })();
  }, [noteId]);

  const grouped = entries.reduce((m, e) => {
    const k = e.source_note_id;
    (m[k] ??= []).push(e);
    return m;
  }, {} as Record<string, Entry[]>);

  return (
    <section class="backlinks-section">
      <button class="backlinks-header" onClick={() => setOpen(o => !o)}>
        {open ? "▼" : "▶"} {t("backlinks.linked")} ({entries.length})
      </button>
      {open && (
        <div class="backlinks-body">
          {Object.entries(grouped).map(([nid, es]) => (
            <div key={nid} class="backlinks-group">
              <button class="backlinks-note" onClick={() => (selectedNoteId.value = nid)}>📄 {nid.slice(0, 8)}…</button>
              <ul>
                {es.map(e => (<li key={e.block_id}>{e.plaintext}</li>))}
              </ul>
            </div>
          ))}
          {entries.length === 0 && <p class="backlinks-empty">{t("backlinks.empty")}</p>}
        </div>
      )}
    </section>
  );
}
