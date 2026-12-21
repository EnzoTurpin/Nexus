import { type UnlistenFn, listen } from "@tauri-apps/api/event";

import { IPC_COMMANDS } from "../constants/IPC_COMMANDS";
import { IPC_EVENTS } from "../constants/IPC_EVENTS";
import type { EmergencyShortcutStatus } from "../types/Ipc.types";
import { call } from "./ipc/call";
import { isEmergencyShortcutStatus } from "./ipc/validators";

function isVersion(value: unknown): value is string {
  return typeof value === "string" && value.length > 0;
}

/** Demande au cœur Rust la version de l'application. */
export function fetchAppVersion(): Promise<string> {
  return call(IPC_COMMANDS.appVersion, isVersion);
}

/** Dit si Ctrl+Alt+Échap est enregistré, ou pris par une autre application. */
export function fetchEmergencyShortcutStatus(): Promise<EmergencyShortcutStatus> {
  return call(IPC_COMMANDS.emergencyShortcutStatus, isEmergencyShortcutStatus);
}

/**
 * Appelle `handler` à chaque arrêt d'urgence (raccourci ou menu de l'icône). L'événement n'a pas
 * de contenu ; la fonction rendue désabonne.
 */
export function onEmergencyStop(handler: () => void): Promise<UnlistenFn> {
  return listen(IPC_EVENTS.emergencyStop, () => {
    handler();
  });
}
