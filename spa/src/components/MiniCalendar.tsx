interface CalProps {
  month: Date;
  highlightedDays: Set<string>;
  selectedKey?: string;
  onSelectDay: (d: Date) => void;
  onPrev: () => void;
  onNext: () => void;
  locale: string;
}

function dayKey(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const dd = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${dd}`;
}

export function MiniCalendar({ month, highlightedDays, selectedKey, onSelectDay, onPrev, onNext, locale }: CalProps) {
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
          const isSelected = selectedKey === k;
          return (
            <button
              key={k}
              class={`cal-day ${has ? "has-notes" : ""} ${isToday ? "today" : ""} ${isSelected ? "selected" : ""}`}
              onClick={() => onSelectDay(d)}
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
