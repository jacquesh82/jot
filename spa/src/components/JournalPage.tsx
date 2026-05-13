import { useEffect, useMemo, useState } from "preact/hooks";
import { ChevronLeft, ChevronRight } from "lucide-react";
import * as api from "../api";
import { encryptBlock } from "../blocks/crypto";
import { BlockEditor } from "./BlockEditor";
import { MiniCalendar } from "./MiniCalendar";
import { t } from "../i18n";
import "./JournalPage.css";

interface Props { date?: string } // YYYY-MM-DD, defaults to today

function todayKey(): string {
  const d = new Date();
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const dd = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${dd}`;
}

function shiftDate(key: string, days: number): string {
  const d = new Date(key + "T00:00:00");
  d.setDate(d.getDate() + days);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

function formatDateHeader(key: string, locale: string): string {
  const d = new Date(key + "T00:00:00");
  const today = todayKey();
  const yest = shiftDate(today, -1);
  const formatted = new Intl.DateTimeFormat(locale, { weekday: "long", day: "numeric", month: "long", year: "numeric" }).format(d);
  if (key === today) return `${formatted} · ${locale.startsWith("fr") ? "aujourd'hui" : locale.startsWith("es") ? "hoy" : locale.startsWith("de") ? "heute" : "today"}`;
  if (key === yest)  return `${formatted} · ${locale.startsWith("fr") ? "hier" : locale.startsWith("es") ? "ayer" : locale.startsWith("de") ? "gestern" : "yesterday"}`;
  return formatted;
}

export function JournalPage({ date }: Props) {
  const locale = (typeof navigator !== "undefined" && navigator.language) || "fr-FR";
  const selectedDate = date ?? todayKey();
  const [noteId, setNoteId] = useState<string | null>(null);
  const [boardId, setBoardId] = useState<string | null>(null);
  const [calMonth, setCalMonth] = useState<Date>(new Date(selectedDate + "T00:00:00"));
  const [daysWithEntries, setDaysWithEntries] = useState<Set<string>>(new Set());

  useEffect(() => {
    setNoteId(null);
    setBoardId(null);
    (async () => {
      try {
        const resp = await api.openJournal(selectedDate);
        setNoteId(resp.note_id);
        setBoardId(resp.board_id);
        if (resp.created) {
          try {
            const ct = await encryptBlock(resp.board_id, resp.note_id, selectedDate);
            await api.patchNoteTitle(resp.note_id, ct);
          } catch { /* non-blocking */ }
        }
      } catch (e) {
        console.warn("openJournal failed", e);
        setNoteId(null);
        setBoardId(null);
      }
    })();
  }, [selectedDate]);

  useEffect(() => {
    (async () => {
      try {
        const rows = await api.fetchTitleRows();
        const days = new Set<string>();
        for (const r of rows) {
          const d = new Date(r.updated_at);
          const y = d.getFullYear();
          const m = String(d.getMonth() + 1).padStart(2, "0");
          const dd = String(d.getDate()).padStart(2, "0");
          days.add(`${y}-${m}-${dd}`);
        }
        setDaysWithEntries(days);
      } catch {}
    })();
  }, [calMonth, selectedDate]);

  const go = (key: string) => { location.hash = `#/journal/${key}`; };

  const headerLabel = useMemo(() => formatDateHeader(selectedDate, locale), [selectedDate, locale]);

  return (
    <div class="journal-page">
      <main class="journal-body">
        <header class="journal-header">
          <button class="day-nav" onClick={() => go(shiftDate(selectedDate, -1))} title={t("journal.prev")}><ChevronLeft size={16} /></button>
          <h1 class="journal-title">{headerLabel}</h1>
          <button class="day-nav" onClick={() => go(shiftDate(selectedDate, 1))} title={t("journal.next")}><ChevronRight size={16} /></button>
          {selectedDate !== todayKey() && <button class="day-today" onClick={() => go(todayKey())}>{t("journal.today")}</button>}
        </header>
        <div class="journal-editor">
          {noteId && boardId
            ? <BlockEditor noteId={noteId} boardId={boardId} />
            : <p class="muted">{t("journal.loading")}</p>}
        </div>
      </main>
      <aside class="journal-calendar">
        <MiniCalendar
          month={calMonth}
          highlightedDays={daysWithEntries}
          selectedKey={selectedDate}
          onSelectDay={(d) => go(`${d.getFullYear()}-${String(d.getMonth()+1).padStart(2,"0")}-${String(d.getDate()).padStart(2,"0")}`)}
          onPrev={() => setCalMonth(m => { const x = new Date(m); x.setMonth(x.getMonth()-1); return x; })}
          onNext={() => setCalMonth(m => { const x = new Date(m); x.setMonth(x.getMonth()+1); return x; })}
          locale={locale}
        />
      </aside>
    </div>
  );
}
