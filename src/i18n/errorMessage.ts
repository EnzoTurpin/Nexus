import { toIpcFailure } from "../services/ipc/IpcFailure";
import { delayText } from "./delayText";
import { t } from "./translate";

/** Texte à afficher pour un échec quelconque, traduit d'après son code IPC. */
export function errorMessage(error: unknown): string {
  const { code, retryAfterSeconds, status } = toIpcFailure(error);
  // Le cœur n'accompagne pas toujours ces codes de leur détail (réponse illisible de l'API).
  if (code === "PIN_LOCKED") {
    return retryAfterSeconds === undefined
      ? t("ipc.error.PIN_LOCKED_NO_DELAY")
      : t("ipc.error.PIN_LOCKED", { delay: delayText(retryAfterSeconds) });
  }
  if (code === "API_ERROR" && status === undefined) return t("ipc.error.API_ERROR_NO_STATUS");
  return t(`ipc.error.${code}`, {
    status: String(status),
  });
}
