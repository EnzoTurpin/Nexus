import { IPC_COMMANDS } from "../constants/IPC_COMMANDS";
import { call } from "./ipc/call";
import { isArrayOf, isString } from "./ipc/guards";

/** Sites où NEXUS n'agit jamais au clavier ni à la souris pour le profil ouvert. */
export function fetchRefusedSites(): Promise<readonly string[]> {
  return call(IPC_COMMANDS.refusedSites, isArrayOf(isString));
}

/** Remplace la liste par `sites` ; rend celle qui est gardée. */
export function setRefusedSites(
  sites: readonly string[],
  pin: string | null,
): Promise<readonly string[]> {
  return call(IPC_COMMANDS.setRefusedSites, isArrayOf(isString), { pin, sites });
}
