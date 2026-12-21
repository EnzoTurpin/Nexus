import { type InvokeArgs, invoke } from "@tauri-apps/api/core";

import type { IpcCommand } from "../../constants/IPC_COMMANDS";
import type { Guard } from "./guards";
import { IpcFailure, toIpcFailure } from "./IpcFailure";

// Seul point d'appel de `invoke` : toute la frontière avec le cœur Rust passe par `src/services/`
// (règle ESLint), et chaque réponse est validée avant d'entrer dans l'interface.

/** Appelle `command`, puis vérifie la réponse avec `guard`. */
export async function call<T>(command: IpcCommand, guard: Guard<T>, args?: InvokeArgs): Promise<T> {
  let value: unknown;
  try {
    value = await invoke<unknown>(command, args);
  } catch (error: unknown) {
    throw toIpcFailure(error);
  }
  if (!guard(value)) throw new IpcFailure("INTERNAL");
  return value;
}
