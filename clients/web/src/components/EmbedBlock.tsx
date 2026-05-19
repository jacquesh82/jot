import { useEffect, useState } from "preact/hooks";
import { decryptBlock } from "../blocks/crypto";

interface Props { blockId: string; depth?: number }

export function EmbedBlock({ blockId, depth = 0 }: Props) {
  const [text, setText] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    (async () => {
      if (depth > 1) { setError("…"); return; }
      try {
        const r = await fetch(`/blocks/${encodeURIComponent(blockId)}`, {
          headers: { Authorization: `Bearer ${localStorage.getItem("token") ?? ""}` },
        });
        if (!r.ok) throw new Error(await r.text());
        const dto = await r.json();
        const metaR = await fetch(`/notes/${dto.note_id}`, {
          headers: { Authorization: `Bearer ${localStorage.getItem("token") ?? ""}` },
        });
        if (!metaR.ok) throw new Error(await metaR.text());
        const meta = await metaR.json();
        const plain = await decryptBlock(meta.board_id, dto.note_id, dto.content);
        setText(plain);
      } catch (e) {
        setError("🔒 inaccessible");
      }
    })();
  }, [blockId, depth]);

  if (error) return <span class="embed-error">{error}</span>;
  if (text === null) return <span class="embed-loading">…</span>;
  return <span class="embed-content">{text}</span>;
}
