import { LOCALE } from "./locale";

const DAY = new Intl.DateTimeFormat(LOCALE, { dateStyle: "long", timeZone: "UTC" });

/** Jour `2026-12-24` en toutes lettres ; rendu tel quel s'il ne se lit pas. */
export function civilDay(day: string): string {
  const date = new Date(`${day}T00:00:00Z`);
  return Number.isNaN(date.getTime()) ? day : DAY.format(date);
}
