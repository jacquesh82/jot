import { useEffect, useState } from "preact/hooks";
import * as api from "../api";
import { decryptBlock, encryptBlock } from "../blocks/crypto";
import { timeAgo } from "../timeAgo";
import { t } from "../i18n";

interface Props {
  blockId: string;
  noteId: string;
  boardId: string;
  onClose: () => void;
  onChanged: () => void;
}

interface Row {
  id: string;
  author_id: string;
  plaintext: string;
  created_at: string;
}

export function BlockCommentsModal({ blockId, noteId, boardId, onClose, onChanged }: Props) {
  const [rows, setRows] = useState<Row[]>([]);
  const [draft, setDraft] = useState("");
  const [posting, setPosting] = useState(false);
  const [loading, setLoading] = useState(true);

  const load = async () => {
    setLoading(true);
    try {
      const list = await api.listBlockComments(blockId);
      const out: Row[] = [];
      for (const c of list) {
        let plain = "";
        try {
          plain = await decryptBlock(boardId, noteId, c.content_b64);
        } catch {
          plain = "(unreadable)";
        }
        out.push({
          id: c.id,
          author_id: c.author_id,
          plaintext: plain,
          created_at: c.created_at,
        });
      }
      setRows(out);
    } catch (e) {
      console.warn("load comments failed", e);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
  }, [blockId]);

  const post = async () => {
    if (!draft.trim()) return;
    setPosting(true);
    try {
      const ct = await encryptBlock(boardId, noteId, draft.trim());
      await api.createBlockComment(blockId, ct);
      setDraft("");
      await load();
      onChanged();
    } catch (e) {
      console.warn("post comment failed", e);
    } finally {
      setPosting(false);
    }
  };

  const remove = async (id: string) => {
    try {
      await api.deleteBlockComment(blockId, id);
      await load();
      onChanged();
    } catch (e) {
      console.warn("delete comment failed", e);
    }
  };

  return (
    <div class="block-history-backdrop" onClick={onClose}>
      <div class="block-history-modal" onClick={(e) => e.stopPropagation()}>
        <header>
          <h3>{t("block.comments.title")}</h3>
          <button onClick={onClose}>✕</button>
        </header>

        {loading && <p class="muted">{t("block.comments.loading")}</p>}
        {!loading && rows.length === 0 && <p class="muted">{t("block.comments.empty")}</p>}

        <ul class="block-comments-list">
          {rows.map((r) => (
            <li key={r.id}>
              <div class="bc-row-author">
                {r.author_id.slice(0, 8)}… · {timeAgo(r.created_at)}
              </div>
              <div class="bc-row-text">{r.plaintext}</div>
              <button
                class="bc-row-delete"
                onClick={() => remove(r.id)}
                title={t("block.comments.delete")}
              >
                ✕
              </button>
            </li>
          ))}
        </ul>

        <div class="block-comments-compose">
          <textarea
            value={draft}
            onInput={(e) => setDraft((e.target as HTMLTextAreaElement).value)}
            placeholder={t("block.comments.placeholder")}
            rows={3}
          />
          <button onClick={post} disabled={posting || !draft.trim()}>
            {posting ? t("block.comments.posting") : t("block.comments.post")}
          </button>
        </div>
      </div>
    </div>
  );
}
