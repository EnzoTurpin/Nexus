import { t } from "../../i18n/translate";

/** Jours depuis lundi : le rang de chacun est son bit dans l'horaire du cœur. */
export const WEEKDAYS = [
  "monday",
  "tuesday",
  "wednesday",
  "thursday",
  "friday",
  "saturday",
  "sunday",
] as const;
export type Weekday = (typeof WEEKDAYS)[number];

const bitOf = (day: Weekday) => 1 << WEEKDAYS.indexOf(day);

export const EVERY_DAY = 0b111_1111;

const TIME = /^([01]\d|2[0-3]):([0-5]\d)$/;

export function includesDay(days: number, day: Weekday): boolean {
  return (days & bitOf(day)) !== 0;
}

export function toggleDay(days: number, day: Weekday): number {
  return days ^ bitOf(day);
}

/** Minute du jour d'une heure « 08:30 », ou `null` si elle est illisible. */
export function parseTime(text: string): number | null {
  const match = TIME.exec(text);
  return match === null ? null : Number(match[1]) * 60 + Number(match[2]);
}

export function timeText(minute: number): string {
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${pad(Math.floor(minute / 60))}:${pad(minute % 60)}`;
}

/** Jours d'une routine, comme « Lundi, jeudi ». */
export function daysText(days: number): string {
  if (days === EVERY_DAY) return t("routines.days.every");
  const names = WEEKDAYS.filter((day) => includesDay(days, day)).map((day) =>
    t(`routines.day.${day}`),
  );
  const text = names.join(", ");
  return text.charAt(0).toUpperCase() + text.slice(1);
}
