import { useEffect, useState } from "preact/hooks";
import * as api from "../api";
import { decryptBlock } from "../blocks/crypto";
import { boardOf } from "../blocks/titleIndex";
import { t } from "../i18n";

interface Props { noteId: string; tag?: string }
interface Hit { block_id: string; source_note_id: string; score: number; plaintext: string; }

export function SuggestionsSection({ noteId, tag }: Props) {
  const [hits, setHits] = useState<Hit[]>([]);
  const [open, setOpen] = useState(false);
  const [enabled, setEnabled] = useState(false);

  const load = async () => {
    try {
      const status = await api.getEmbeddingStatus();
      setEnabled(status.enabled);
      if (!status.enabled) { setHits([]); return; }
      const raw = await api.suggestionsRelated({ note_id: tag ? undefined : noteId, tag, top_k: 5 });
      const out: Hit[] = [];
      for (const h of raw) {
        try {
          const board = boardOf(h.source_note_id) ?? "";
          const text = board ? await decryptBlock(board, h.source_note_id, h.snippet_b64) : "";
          out.push({ block_id: h.block_id, source_note_id: h.source_note_id, score: h.score, plaintext: text });
        } catch {}
      }
      setHits(out);
    } catch (e) { console.warn("suggestions load failed", e); }
  };

  useEffect(() => { if (open) load(); }, [open, noteId, tag]);

  return (
    <section class="suggestions-section">
      <button class="suggestions-header" onClick={() => setOpen(o => !o)}>
        {open ? "▼" : "▶"} {t("suggestions.title")} ({enabled ? hits.length : "off"})
      </button>
      {open && enabled && (
        <ul>{hits.map(h => (
          <li key={h.block_id}>
            <span class="score">{(h.score * 100).toFixed(0)}%</span>
            <span class="text">{h.plaintext}</span>
          </li>
        ))}
        </ul>
      )}
      {open && !enabled && <p class="suggestions-off">{t("suggestions.off")}</p>}
    </section>
  );
}
