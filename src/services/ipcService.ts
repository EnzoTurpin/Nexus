import { invoke } from "@tauri-apps/api/core";

import { IPC_COMMANDS } from "../constants/IPC_COMMANDS";

// Seul module autorisé à appeler `invoke` : toute la frontière avec le cœur Rust passe par ici,
// et chaque réponse est validée avant d'entrer dans l'interface.

/** Demande au cœur Rust la version de l'application. */
export async function fetchAppVersion(): Promise<string> {
  const version = await invoke<unknown>(IPC_COMMANDS.appVersion);
  if (typeof version !== "string" || version.length === 0) {
    throw new TypeError(`Réponse inattendue de la commande ${IPC_COMMANDS.appVersion}`);
  }
  return version;
}
