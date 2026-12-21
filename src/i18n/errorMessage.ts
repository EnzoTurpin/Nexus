import { toIpcFailure } from "../services/ipc/IpcFailure";
import { t } from "./translate";

/** Texte à afficher pour un échec quelconque, traduit d'après son code IPC. */
export function errorMessage(error: unknown): string {
  const { code, retryAfterSeconds, status } = toIpcFailure(error);
  // Le cœur n'accompagne pas toujours ces codes de leur détail (réponse illisible de l'API).
  if (code === "PIN_LOCKED" && retryAfterSeconds === undefined) {
    return t("ipc.error.PIN_LOCKED_NO_DELAY");
  }
  if (code === "API_ERROR" && status === undefined) return t("ipc.error.API_ERROR_NO_STATUS");
  return t(`ipc.error.${code}`, {
    seconds: String(retryAfterSeconds),
    status: String(status),
  });
}
