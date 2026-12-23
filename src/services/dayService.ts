import { IPC_COMMANDS } from "../constants/IPC_COMMANDS";
import type { DaySummary } from "../types/Ipc.types";
import { call } from "./ipc/call";
import { isDaySummary } from "./ipc/validators";

/** Prochain rappel et tâches à faire du profil ouvert. */
export function fetchDaySummary(): Promise<DaySummary> {
  return call(IPC_COMMANDS.daySummary, isDaySummary);
}
