import { IPC_COMMANDS } from "../constants/IPC_COMMANDS";
import type { Routine, RoutineInput, TurnOutcome } from "../types/Ipc.types";
import { call } from "./ipc/call";
import { isArrayOf } from "./ipc/guards";
import { turnChannel, type TurnListener } from "./ipc/turnChannel";
import { isRoutine, isTurnOutcome } from "./ipc/validators";

const isRoutines = isArrayOf(isRoutine);

/** Routines du profil ouvert, avec ce qui attend (ADR-0025). */
export function fetchRoutines(): Promise<readonly Routine[]> {
  return call(IPC_COMMANDS.routines, isRoutines);
}

export function addRoutine(routine: RoutineInput, pin: string | null): Promise<readonly Routine[]> {
  return call(IPC_COMMANDS.addRoutine, isRoutines, { pin, routine });
}

/** Suspend ou reprend une routine ; reprise, elle ne rattrape rien. */
export function setRoutineActive(id: number, active: boolean): Promise<readonly Routine[]> {
  return call(IPC_COMMANDS.setRoutineActive, isRoutines, { id, active });
}

export function deleteRoutine(id: number): Promise<readonly Routine[]> {
  return call(IPC_COMMANDS.deleteRoutine, isRoutines, { id });
}

/** Écarte les échéances manquées des routines `ids`. */
export function dismissRoutines(ids: readonly number[]): Promise<readonly Routine[]> {
  return call(IPC_COMMANDS.dismissRoutines, isRoutines, { ids });
}

/** Exécute une routine dont l'heure est passée, comme un message. */
export function runRoutine(id: number, listener: TurnListener): Promise<TurnOutcome> {
  return call(IPC_COMMANDS.runRoutine, isTurnOutcome, { id, onEvent: turnChannel(listener) });
}
