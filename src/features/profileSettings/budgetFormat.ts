import { LOCALE } from "../../i18n/locale";

// Budget mensuel saisi en dollars, stocké en micro-dollars par le cœur (ADR-0012).

const MICROS_PER_CENT = 10_000;
const MICROS_PER_DOLLAR = 1_000_000;
/** Jusqu'à 99 999,99 $ : au-delà, la saisie est sans doute une faute de frappe. */
const BUDGET_PATTERN = /^(\d{1,5})(?:[.,](\d{1,2}))?$/;

export type BudgetInput =
  { readonly valid: true; readonly micros: number | null } | { readonly valid: false };

/** Montant saisi : vide pour aucun budget, sinon un montant positif d'au plus deux décimales. */
export function parseBudget(text: string): BudgetInput {
  const trimmed = text.trim();
  if (trimmed === "") return { valid: true, micros: null };
  const match = BUDGET_PATTERN.exec(trimmed);
  if (match === null) return { valid: false };
  const dollars = Number(match[1] ?? "");
  const cents = Number((match[2] ?? "").padEnd(2, "0"));
  const total = dollars * 100 + cents;
  return total === 0 ? { valid: false } : { valid: true, micros: total * MICROS_PER_CENT };
}

/** Budget enregistré, tel qu'on le retape : « 15 », « 12,50 », vide sans budget. */
export function budgetText(micros: number | null): string {
  if (micros === null) return "";
  return (micros / MICROS_PER_DOLLAR).toFixed(2).replace(".", ",").replace(/,00$/, "");
}

const DOLLARS = new Intl.NumberFormat(LOCALE, {
  style: "currency",
  currency: "USD",
  currencyDisplay: "narrowSymbol",
});

/** Montant affiché, par exemple « 9,00 $ ». */
export function formatDollars(micros: number): string {
  return DOLLARS.format(micros / MICROS_PER_DOLLAR);
}

const MONTH = new Intl.DateTimeFormat(LOCALE, {
  month: "long",
  year: "numeric",
  timeZone: "UTC",
});

/** Mois de facturation, par exemple « décembre 2026 ». */
export function monthLabel(year: number, month: number): string {
  return MONTH.format(new Date(Date.UTC(year, month - 1, 1)));
}
