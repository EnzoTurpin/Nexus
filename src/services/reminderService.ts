import { IPC_COMMANDS } from "../constants/IPC_COMMANDS";
import type { MissedReminders } from "../types/Ipc.types";
import { call } from "./ipc/call";
import { isMissedReminders } from "./ipc/validators";

/** Rappels manqués du profil ouvert, pas encore vus. */
export function missedReminders(): Promise<MissedReminders> {
  return call(IPC_COMMANDS.missedReminders, isMissedReminders);
}

/** Note vus les rappels `ids` de `profile` ; rend ceux qui restent à montrer. */
export function acknowledgeMissedReminders(
  profile: string,
  ids: readonly number[],
): Promise<MissedReminders> {
  return call(IPC_COMMANDS.acknowledgeMissedReminders, isMissedReminders, { profile, ids });
}
