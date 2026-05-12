import { useEffect, useState } from "preact/hooks";
import * as api from "../api";
import { decryptBlock } from "../blocks/crypto";
import { timeAgo } from "../timeAgo";
import { t } from "../i18n";

interface Props {
  blockId: string;
  noteId: string;
  boardId: string;
  onClose: () => void;
  onRestored: () => void;
}

interface Row {
  id: string;
  preview: string;
  created_at: string;
}

export function BlockHistoryModal({ blockId, noteId, boardId, onClose, onRestored }: Props) {
  const [rows, setRows] = useState<Row[]>([]);
  const [loading, setLoading] = useState(true);

  const load = async () => {
    setLoading(true);
    try {
      const versions = await api.listBlockVersions(blockId);
      const out: Row[] = [];
      for (const v of versions) {
        let preview = "";
        try {
          preview = (await decryptBlock(boardId, noteId, v.content_b64)).slice(0, 80);
        } catch {
          preview = "(unreadable)";
        }
        out.push({ id: v.id, preview, created_at: v.created_at });
      }
      setRows(out);
    } catch (e) {
      console.warn("load versions failed", e);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
  }, [blockId]);

  return (
    <div class="block-history-backdrop" onClick={onClose}>
      <div class="block-history-modal" onClick={(e) => e.stopPropagation()}>
        <header>
          <h3>{t("block.history.title")}</h3>
          <button onClick={onClose}>✕</button>
        </header>
        {loading && <p class="muted">{t("block.history.loading")}</p>}
        {!loading && rows.length === 0 && <p class="muted">{t("block.history.empty")}</p>}
        <ul>
          {rows.map((r) => (
            <li key={r.id}>
              <div class="bh-row-text">
                {r.preview || <em class="muted">{t("block.history.emptyContent")}</em>}
              </div>
              <div class="bh-row-meta">
                <span>{timeAgo(r.created_at)}</span>
                <button
                  onClick={async () => {
                    try {
                      await api.restoreBlockVersion(blockId, r.id);
                      onRestored();
                      onClose();
                    } catch (e) {
                      console.warn("restore failed", e);
                    }
                  }}
                >
                  {t("block.history.restore")}
                </button>
              </div>
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}
