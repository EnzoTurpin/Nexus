import { IPC_COMMANDS } from "../constants/IPC_COMMANDS";
import type { Application } from "../types/Ipc.types";
import { call } from "./ipc/call";
import { isArrayOf } from "./ipc/guards";
import { isApplication } from "./ipc/validators";

/** Applications que le profil ouvert peut autoriser, avec celles qu'il autorise déjà. */
export function fetchApplications(): Promise<readonly Application[]> {
  return call(IPC_COMMANDS.applications, isArrayOf(isApplication));
}

/** Remplace les applications autorisées par `ids` ; rend la liste relue. */
export function setAllowedApplications(
  ids: readonly string[],
  pin: string | null,
): Promise<readonly Application[]> {
  return call(IPC_COMMANDS.setAllowedApplications, isArrayOf(isApplication), { pin, ids });
}
