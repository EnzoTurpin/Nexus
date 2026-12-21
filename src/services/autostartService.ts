import { IPC_COMMANDS } from "../constants/IPC_COMMANDS";
import type { AutostartStatus } from "../types/Ipc.types";
import { call } from "./ipc/call";
import { isAutostartStatus } from "./ipc/validators";

// Démarrage de NEXUS avec Windows (ADR-0016) : Windows fait foi, l'état est relu à chaque fois.

export function fetchAutostartStatus(): Promise<AutostartStatus> {
  return call(IPC_COMMANDS.autostartStatus, isAutostartStatus);
}

/** Change le réglage et rend l'état relu dans Windows. */
export function setAutostart(enabled: boolean): Promise<AutostartStatus> {
  return call(IPC_COMMANDS.setAutostart, isAutostartStatus, { enabled });
}
