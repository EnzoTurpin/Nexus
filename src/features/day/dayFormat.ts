import { LOCALE, TIME_ZONE } from "../../i18n/locale";

const DAY_KEY = new Intl.DateTimeFormat("en-CA", { timeZone: TIME_ZONE });
const TIME = new Intl.DateTimeFormat(LOCALE, { timeStyle: "short", timeZone: TIME_ZONE });
const DAY_AND_TIME = new Intl.DateTimeFormat(LOCALE, {
  day: "numeric",
  month: "short",
  hour: "2-digit",
  minute: "2-digit",
  timeZone: TIME_ZONE,
});
const CIVIL_DAY = new Intl.DateTimeFormat(LOCALE, {
  day: "numeric",
  month: "long",
  timeZone: "UTC",
});

/** Heure d'un rappel, précédée du jour s'il ne tombe pas aujourd'hui ; `null` si illisible. */
export function reminderTime(dueAt: string, now: Date): string | null {
  const due = new Date(dueAt);
  if (Number.isNaN(due.getTime())) return null;
  return (DAY_KEY.format(due) === DAY_KEY.format(now) ? TIME : DAY_AND_TIME).format(due);
}

/** Échéance d'une tâche (AAAA-MM-JJ, sans heure), par exemple « 24 décembre ». */
export function taskDay(date: string): string | null {
  const day = new Date(`${date}T00:00:00Z`);
  return Number.isNaN(day.getTime()) ? null : CIVIL_DAY.format(day);
}
