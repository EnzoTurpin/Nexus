import { IPC_COMMANDS } from "../constants/IPC_COMMANDS";
import type { AllowedFolder } from "../types/Ipc.types";
import { call } from "./ipc/call";
import { isArrayOf, isNullable } from "./ipc/guards";
import { isAllowedFolder } from "./ipc/validators";

/** Dossiers que le profil ouvert autorise. */
export function fetchAllowedFolders(): Promise<readonly AllowedFolder[]> {
  return call(IPC_COMMANDS.allowedFolders, isArrayOf(isAllowedFolder));
}

/**
 * Ouvre la fenêtre de choix de Windows et autorise le dossier choisi ; rend la liste relue, ou
 * `null` si l'utilisateur ferme la fenêtre.
 */
export function addFolder(pin: string | null): Promise<readonly AllowedFolder[] | null> {
  return call(IPC_COMMANDS.addFolder, isNullable(isArrayOf(isAllowedFolder)), { pin });
}

/** Retire un dossier ; rend la liste relue. */
export function removeFolder(id: number, pin: string | null): Promise<readonly AllowedFolder[]> {
  return call(IPC_COMMANDS.removeFolder, isArrayOf(isAllowedFolder), { pin, id });
}
