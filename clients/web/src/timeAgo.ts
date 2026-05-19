/** Short relative time formatter for note/block dates.
 *  Returns e.g. "il y a 2h", "hier", "12 mai", or "12 mai 2024".
 *  Uses navigator.language for locale formatting; falls back to "fr-FR". */
export function timeAgo(iso: string | undefined | null, now: Date = new Date()): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (isNaN(d.getTime())) return "";
  const diffSec = (now.getTime() - d.getTime()) / 1000;
  const locale = (typeof navigator !== "undefined" && navigator.language) || "fr-FR";

  if (diffSec < 60) return rt(locale, -Math.round(diffSec), "second");
  if (diffSec < 3600) return rt(locale, -Math.round(diffSec / 60), "minute");
  if (diffSec < 86400) return rt(locale, -Math.round(diffSec / 3600), "hour");
  if (diffSec < 7 * 86400) return rt(locale, -Math.round(diffSec / 86400), "day");

  const sameYear = d.getFullYear() === now.getFullYear();
  return new Intl.DateTimeFormat(locale, sameYear
    ? { day: "numeric", month: "short" }
    : { day: "numeric", month: "short", year: "numeric" }
  ).format(d);
}

function rt(locale: string, value: number, unit: Intl.RelativeTimeFormatUnit): string {
  return new Intl.RelativeTimeFormat(locale, { numeric: "auto" }).format(value, unit);
}
