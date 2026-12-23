import { LOCALE } from "./locale";

const MICROS_PER_DOLLAR = 1_000_000;

const DOLLARS = new Intl.NumberFormat(LOCALE, {
  style: "currency",
  currency: "USD",
  currencyDisplay: "narrowSymbol",
});

/** Montant affiché, par exemple « 9,00 $ ». */
export function formatDollars(micros: number): string {
  return DOLLARS.format(micros / MICROS_PER_DOLLAR);
}
