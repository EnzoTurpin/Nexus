import { IPC_COMMANDS } from "../constants/IPC_COMMANDS";
import type { Application } from "../types/Ipc.types";
import { call } from "./ipc/call";
import { isArrayOf } from "./ipc/guards";
import { isApplication } from "./ipc/validators";

/** Applications que NEXUS peut ouvrir, avec celles que le profil ouvert bloque. */
export function fetchApplications(): Promise<readonly Application[]> {
  return call(IPC_COMMANDS.applications, isArrayOf(isApplication));
}

/** Remplace les applications bloquées par `ids` ; rend la liste relue. */
export function setBlockedApplications(
  ids: readonly string[],
  pin: string | null,
): Promise<readonly Application[]> {
  return call(IPC_COMMANDS.setBlockedApplications, isArrayOf(isApplication), { pin, ids });
}

/** Applications où NEXUS pourrait agir au clavier et à la souris ; celles que le profil autorise sont cochées. */
export function fetchControllableApplications(): Promise<readonly Application[]> {
  return call(IPC_COMMANDS.controllableApplications, isArrayOf(isApplication));
}

/** Remplace les applications autorisées par `ids` ; rend la liste relue. */
export function setControlledApplications(
  ids: readonly string[],
  pin: string | null,
): Promise<readonly Application[]> {
  return call(IPC_COMMANDS.setControlledApplications, isArrayOf(isApplication), { pin, ids });
}
