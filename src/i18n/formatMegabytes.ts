import { LOCALE } from "./locale";
import { t } from "./translate";

const FORMAT = new Intl.NumberFormat(LOCALE, { maximumFractionDigits: 0 });

/** Taille en mégaoctets entiers, par exemple « 672 Mo ». */
export function formatMegabytes(bytes: number): string {
  return t("voice.size.megabytes", { count: FORMAT.format(bytes / 1_000_000) });
}
