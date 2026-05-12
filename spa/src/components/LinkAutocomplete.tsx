import { useEffect, useState } from "preact/hooks";
import * as api from "../api";
import { snapshot as titleSnapshot } from "../blocks/titleIndex";

export type Trigger = "page" | "tag";

interface Props {
  trigger: Trigger;
  query: string;
  position: { x: number; y: number };
  onPick: (label: string, isNew: boolean) => void;
  onClose: () => void;
}

export function LinkAutocomplete({ trigger, query, position, onPick, onClose }: Props) {
  const [items, setItems] = useState<{ label: string; isExisting: boolean }[]>([]);
  const [active, setActive] = useState(0);

  useEffect(() => {
    (async () => {
      const q = query.trim().toLowerCase();
      if (trigger === "page") {
        const titles = Array.from(titleSnapshot().keys());
        const matches = titles.filter(t => t.startsWith(q)).slice(0, 5).map(label => ({ label, isExisting: true }));
        // Always offer a "Create" entry when the query is non-empty and isn't already present.
        if (q && !matches.some(m => m.label === q)) matches.push({ label: query, isExisting: false });
        setItems(matches);
      } else {
        try {
          const tags = await api.listTags();
          const matches = tags.map(t => t.name).filter(n => n.toLowerCase().startsWith(q)).slice(0, 5)
            .map(label => ({ label, isExisting: true }));
          if (q && !matches.some(m => m.label === q)) matches.push({ label: query, isExisting: false });
          setItems(matches);
        } catch { setItems(query ? [{ label: query, isExisting: false }] : []); }
      }
      setActive(0);
    })();
  }, [trigger, query]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      // Always intercept these keys when the dropdown is mounted, even if items is empty,
      // so they don't bleed through to the BlockEditor's onKeyDown (which would create a
      // new block on Enter, indent on Tab, etc.).
      if (e.key === "ArrowDown") {
        e.preventDefault(); e.stopPropagation();
        if (items.length > 0) setActive(a => (a + 1) % items.length);
      } else if (e.key === "ArrowUp") {
        e.preventDefault(); e.stopPropagation();
        if (items.length > 0) setActive(a => (a - 1 + items.length) % items.length);
      } else if (e.key === "Enter" || e.key === "Tab") {
        if (items.length === 0) return;
        e.preventDefault(); e.stopPropagation();
        const it = items[active];
        if (it) onPick(it.label, !it.isExisting);
      } else if (e.key === "Escape") {
        e.preventDefault(); e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [items, active]);

  return (
    <div class="link-autocomplete" style={{ position: "fixed", left: `${position.x}px`, top: `${position.y}px` }}>
      {items.length === 0 && <div class="ac-empty">No matches</div>}
      {items.map((it, i) => (
        <button class={i === active ? "active" : ""} onMouseEnter={() => setActive(i)} onClick={() => onPick(it.label, !it.isExisting)} key={it.label}>
          {it.isExisting ? it.label : <>➕ Create "{it.label}"</>}
        </button>
      ))}
    </div>
  );
}
