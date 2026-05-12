import { useEffect, useState } from "preact/hooks";
import * as api from "../api";
import { decryptBlock } from "../blocks/crypto";
import { boardOf } from "../blocks/titleIndex";
import { selectedNoteId } from "../selectedNote";
import { t } from "../i18n";

interface Props { name: string }
interface Row { block_id: string; note_id: string; plaintext: string; }

export function TagPage({ name }: Props) {
  const [rows, setRows] = useState<Row[]>([]);
  const [tagColor, setTagColor] = useState<string | undefined>();

  useEffect(() => {
    (async () => {
      try {
        const ids = await api.blocksWithTag(name);
        const out: Row[] = [];
        for (const bid of ids) {
          try {
            const r = await fetch(`/blocks/${bid}`, { headers: { Authorization: `Bearer ${localStorage.getItem("token") ?? ""}` } }).then(x => x.json());
            const board = boardOf(r.note_id) ?? "";
            const text = board ? await decryptBlock(board, r.note_id, r.content) : "(unreadable)";
            out.push({ block_id: bid, note_id: r.note_id, plaintext: text });
          } catch {}
        }
        setRows(out);
        try {
          const all = await api.listTags();
          const me = all.find(tg => tg.name === name);
          setTagColor(me?.color ?? undefined);
        } catch {}
      } catch (e) { console.warn("tag page fetch failed", e); }
    })();
  }, [name]);

  return (
    <div class="tag-page">
      <header>
        <h1>#{name}</h1>
        <input type="color" value={tagColor ?? "#888888"} onInput={async (e) => {
          const c = (e.target as HTMLInputElement).value;
          setTagColor(c);
          try { await api.putTag(name, c); } catch {}
        }} />
        <span class="tag-page-count">{rows.length} {t("tag.blocks")}</span>
      </header>
      {rows.length === 0 && <p>{t("tag.empty")}</p>}
      <ul>
        {rows.map(r => (
          <li key={r.block_id} onClick={() => (selectedNoteId.value = r.note_id)} style={{ cursor: "pointer" }}>
            {r.plaintext}
          </li>
        ))}
      </ul>
    </div>
  );
}
