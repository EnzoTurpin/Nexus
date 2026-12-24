import { t } from "./translate";

const PER_MINUTE = 60;
const PER_HOUR = 60 * PER_MINUTE;

/** Attente en clair, arrondie au-dessus : un essai fait à la fin annoncée n'est jamais trop tôt. */
export function delayText(seconds: number): string {
  if (seconds < PER_MINUTE) return t("ipc.delay.seconds", { count: String(seconds) });
  const minutes = Math.ceil(seconds / PER_MINUTE);
  if (minutes < PER_MINUTE) return t("ipc.delay.minutes", { count: String(minutes) });
  return t("ipc.delay.hours", { count: String(Math.ceil(seconds / PER_HOUR)) });
}
