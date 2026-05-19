import { useEffect, useMemo, useState } from "preact/hooks";
import { Search } from "lucide-react";
import * as api from "../api";
import { decryptBlock } from "../blocks/crypto";
import { selectedNoteId } from "../selectedNote";
import { timeAgo } from "../timeAgo";
import { t } from "../i18n";
import "./LibraryPage.css";

interface Entry {
  id: string;
  board_id: string;
  title: string;
  updated_at: string;
}

export function LibraryPage() {
  const [entries, setEntries] = useState<Entry[]>([]);
  const [query, setQuery] = useState("");
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    (async () => {
      setLoading(true);
      try {
        const rows = await api.fetchTitleRows();
        const out: Entry[] = [];
        for (const r of rows) {
          if (!r.title_b64) continue;
          try {
            const title = (await decryptBlock(r.board_id, r.id, r.title_b64)).trim();
            if (!title) continue;
            out.push({ id: r.id, board_id: r.board_id, title, updated_at: r.updated_at });
          } catch { /* unreadable */ }
        }
        setEntries(out);
      } catch (e) { console.warn("library load failed", e); }
      finally { setLoading(false); }
    })();
  }, []);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return entries;
    return entries.filter(e => e.title.toLowerCase().includes(q));
  }, [entries, query]);

  return (
    <div class="library-page">
      <header>
        <h1>{t("library.title")}</h1>
        <div class="library-search">
          <Search size={14} />
          <input
            type="text"
            placeholder={t("library.searchPlaceholder")}
            value={query}
            onInput={(e) => setQuery((e.target as HTMLInputElement).value)}
            autoFocus
          />
        </div>
      </header>

      {loading && <p class="muted">{t("library.loading")}</p>}
      {!loading && filtered.length === 0 && (
        <p class="muted">{query ? t("library.noMatches") : t("library.empty")}</p>
      )}

      <ul class="library-list">
        {filtered.map(e => (
          <li key={e.id} onClick={() => (selectedNoteId.value = e.id)}>
            <span class="lib-title">{e.title}</span>
            <span class="lib-date">{timeAgo(e.updated_at)}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}
