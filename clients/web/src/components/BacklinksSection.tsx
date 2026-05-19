import { useEffect, useState } from "preact/hooks";
import * as api from "../api";
import { decryptBlock } from "../blocks/crypto";
import { boardOf } from "../blocks/titleIndex";
import { selectedNoteId } from "../selectedNote";
import { timeAgo } from "../timeAgo";
import { t } from "../i18n";

interface Props { noteId: string }
interface Entry { block_id: string; source_note_id: string; plaintext: string; updated_at?: string; source_title?: string; }

export function BacklinksSection({ noteId }: Props) {
  const [entries, setEntries] = useState<Entry[]>([]);
  const [titles, setTitles] = useState<Record<string, string>>({});
  const [open, setOpen] = useState(true);

  useEffect(() => {
    (async () => {
      try {
        const rows = await api.noteBacklinks(noteId);
        const out: Entry[] = [];
        const titleMap: Record<string, string> = {};
        for (const r of rows) {
          try {
            const blockResp = await fetch(`/blocks/${r.source_block_id}`, {
              headers: { Authorization: `Bearer ${localStorage.getItem("token") ?? ""}` },
            }).then(x => x.json());
            const board = boardOf(r.source_note_id) ?? "";
            const text = board ? await decryptBlock(board, r.source_note_id, blockResp.content) : "(unreadable)";
            out.push({
              block_id: r.source_block_id,
              source_note_id: r.source_note_id,
              plaintext: text,
              updated_at: blockResp.updated_at,
            });
            // Resolve the source note's title once per note id.
            if (!titleMap[r.source_note_id]) {
              try {
                const meta = await api.fetchNoteMeta(r.source_note_id);
                if (meta.title_b64 && board) {
                  titleMap[r.source_note_id] = await decryptBlock(board, r.source_note_id, meta.title_b64);
                }
              } catch { /* ignore */ }
            }
          } catch { /* skip unreadable */ }
        }
        setTitles(titleMap);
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
              <button class="backlinks-note" onClick={() => (selectedNoteId.value = nid)}>
                📄 {titles[nid] || t("editor.untitled")}
              </button>
              <ul>
                {es.map(e => (
                  <li key={e.block_id}>
                    <span class="bl-text">{e.plaintext}</span>
                    {e.updated_at && <span class="bl-date">{timeAgo(e.updated_at)}</span>}
                  </li>
                ))}
              </ul>
            </div>
          ))}
          {entries.length === 0 && <p class="backlinks-empty">{t("backlinks.empty")}</p>}
        </div>
      )}
    </section>
  );
}
