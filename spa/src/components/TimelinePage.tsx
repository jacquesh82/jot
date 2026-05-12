import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import * as api from "../api";
import { decryptBlock } from "../blocks/crypto";
import { selectedNoteId } from "../selectedNote";
import { timeAgo } from "../timeAgo";
import { t } from "../i18n";
import "./TimelinePage.css";

interface Entry {
  id: string;
  board_id: string;
  title: string;
  updated_at: string; // RFC3339
}

interface DayBucket {
  date: Date;        // midnight local
  key: string;       // YYYY-MM-DD
  entries: Entry[];
}

function dayKey(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const dd = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${dd}`;
}

function startOfDay(d: Date): Date {
  const x = new Date(d);
  x.setHours(0, 0, 0, 0);
  return x;
}

function formatDayHeader(d: Date, locale: string): string {
  const today = startOfDay(new Date());
  const yest = new Date(today); yest.setDate(today.getDate() - 1);
  const base = new Intl.DateTimeFormat(locale, {
    weekday: "long",
    day: "numeric",
    month: "long",
    year: d.getFullYear() === today.getFullYear() ? undefined : "numeric",
  }).format(d);
  if (dayKey(d) === dayKey(today)) return base + " · " + (locale.startsWith("fr") ? "aujourd'hui" : locale.startsWith("es") ? "hoy" : locale.startsWith("de") ? "heute" : "today");
  if (dayKey(d) === dayKey(yest))  return base + " · " + (locale.startsWith("fr") ? "hier" : locale.startsWith("es") ? "ayer" : locale.startsWith("de") ? "gestern" : "yesterday");
  return base;
}

export function TimelinePage() {
  const [buckets, setBuckets] = useState<DayBucket[]>([]);
  const [loading, setLoading] = useState(true);
  const [calMonth, setCalMonth] = useState<Date>(startOfDay(new Date()));
  const sectionRefs = useRef<Map<string, HTMLElement>>(new Map());
  const locale = (typeof navigator !== "undefined" && navigator.language) || "fr-FR";

  useEffect(() => {
    (async () => {
      setLoading(true);
      try {
        const rows = await api.fetchTitleRows();
        const entries: Entry[] = [];
        for (const r of rows) {
          let title = "";
          if (r.title_b64) {
            try { title = (await decryptBlock(r.board_id, r.id, r.title_b64)).trim(); }
            catch { /* unreadable */ }
          }
          entries.push({ id: r.id, board_id: r.board_id, title, updated_at: r.updated_at });
        }
        const byKey = new Map<string, DayBucket>();
        for (const e of entries) {
          const d = startOfDay(new Date(e.updated_at));
          const key = dayKey(d);
          let bucket = byKey.get(key);
          if (!bucket) { bucket = { date: d, key, entries: [] }; byKey.set(key, bucket); }
          bucket.entries.push(e);
        }
        for (const b of byKey.values()) b.entries.sort((a, b) => b.updated_at.localeCompare(a.updated_at));
        const sorted = Array.from(byKey.values()).sort((a, b) => b.key.localeCompare(a.key));
        setBuckets(sorted);
      } catch (e) { console.warn("timeline load failed", e); }
      finally { setLoading(false); }
    })();
  }, []);

  const jumpToDay = (d: Date) => {
    const key = dayKey(d);
    const el = sectionRefs.current.get(key);
    if (el) {
      el.scrollIntoView({ behavior: "smooth", block: "start" });
      el.classList.add("flash-highlight");
      setTimeout(() => el.classList.remove("flash-highlight"), 1500);
    }
  };

  const daysWithNotes = useMemo(() => new Set(buckets.map(b => b.key)), [buckets]);

  return (
    <div class="timeline-page">
      <main class="timeline-body">
        <h1>{t("timeline.title")}</h1>
        {loading && <p class="muted">{t("timeline.loading")}</p>}
        {!loading && buckets.length === 0 && <p class="muted">{t("timeline.empty")}</p>}
        {buckets.map(b => (
          <section
            key={b.key}
            data-day={b.key}
            ref={(el) => { if (el) sectionRefs.current.set(b.key, el as HTMLElement); }}
            class="timeline-bucket"
          >
            <h2>{formatDayHeader(b.date, locale)}</h2>
            <ul>
              {b.entries.map(e => (
                <li key={e.id} onClick={() => (selectedNoteId.value = e.id)}>
                  <span class="tl-title">{e.title || t("editor.untitled")}</span>
                  <span class="tl-time">{timeAgo(e.updated_at)}</span>
                </li>
              ))}
            </ul>
          </section>
        ))}
      </main>
      <aside class="timeline-calendar">
        <MiniCalendar
          month={calMonth}
          highlightedDays={daysWithNotes}
          onSelectDay={jumpToDay}
          onPrev={() => setCalMonth(m => { const x = new Date(m); x.setMonth(x.getMonth() - 1); return x; })}
          onNext={() => setCalMonth(m => { const x = new Date(m); x.setMonth(x.getMonth() + 1); return x; })}
          locale={locale}
        />
      </aside>
    </div>
  );
}

interface CalProps {
  month: Date;
  highlightedDays: Set<string>;
  onSelectDay: (d: Date) => void;
  onPrev: () => void;
  onNext: () => void;
  locale: string;
}

function MiniCalendar({ month, highlightedDays, onSelectDay, onPrev, onNext, locale }: CalProps) {
  const first = new Date(month.getFullYear(), month.getMonth(), 1);
  const last = new Date(month.getFullYear(), month.getMonth() + 1, 0);
  const firstWeekDay = (first.getDay() + 6) % 7;
  const daysInMonth = last.getDate();
  const cells: (Date | null)[] = [];
  for (let i = 0; i < firstWeekDay; i++) cells.push(null);
  for (let d = 1; d <= daysInMonth; d++) cells.push(new Date(month.getFullYear(), month.getMonth(), d));
  while (cells.length % 7 !== 0) cells.push(null);

  const todayKey = dayKey(new Date());
  const monthLabel = new Intl.DateTimeFormat(locale, { month: "long", year: "numeric" }).format(month);
  const weekdays: string[] = [];
  for (let i = 0; i < 7; i++) {
    const ref = new Date(2025, 5, 2 + i); // 2025-06-02 is a Monday
    weekdays.push(new Intl.DateTimeFormat(locale, { weekday: "short" }).format(ref));
  }

  return (
    <div class="mini-calendar">
      <header>
        <button onClick={onPrev}>‹</button>
        <span>{monthLabel}</span>
        <button onClick={onNext}>›</button>
      </header>
      <div class="cal-grid cal-weekdays">
        {weekdays.map(w => <span key={w}>{w}</span>)}
      </div>
      <div class="cal-grid cal-days">
        {cells.map((d, i) => {
          if (!d) return <span key={`empty-${i}`} />;
          const k = dayKey(d);
          const has = highlightedDays.has(k);
          const isToday = k === todayKey;
          return (
            <button
              key={k}
              class={`cal-day ${has ? "has-notes" : ""} ${isToday ? "today" : ""}`}
              onClick={() => onSelectDay(d)}
              disabled={!has}
              title={k}
            >
              {d.getDate()}
            </button>
          );
        })}
      </div>
    </div>
  );
}
