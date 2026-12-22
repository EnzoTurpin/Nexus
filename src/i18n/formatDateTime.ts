import { LOCALE, TIME_ZONE } from "./locale";

const DATE_FORMAT = new Intl.DateTimeFormat(LOCALE, {
  dateStyle: "long",
  timeStyle: "short",
  timeZone: TIME_ZONE,
});

/** Date et heure de `instant` (RFC 3339) à afficher, ou `null` s'il est illisible. */
export function formatDateTime(instant: string): string | null {
  const at = new Date(instant);
  return Number.isNaN(at.getTime()) ? null : DATE_FORMAT.format(at);
}
