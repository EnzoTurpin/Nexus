import { IPC_COMMANDS } from "../constants/IPC_COMMANDS";
import type { Memory } from "../types/Ipc.types";
import { call } from "./ipc/call";
import { isArrayOf } from "./ipc/guards";
import { isMemory } from "./ipc/validators";

const isMemories = isArrayOf(isMemory);

/** Souvenirs du profil ouvert, du plus récemment écrit au plus ancien (ADR-0027). */
export function fetchMemories(): Promise<readonly Memory[]> {
  return call(IPC_COMMANDS.memories, isMemories);
}

/** Remplace le texte du souvenir, refusé s'il a changé depuis qu'il est affiché. */
export function correctMemory(memory: Memory, content: string): Promise<readonly Memory[]> {
  const args = { id: memory.id, shown: memory.content, content };
  return call(IPC_COMMANDS.correctMemory, isMemories, args);
}

/** Oublie le souvenir, sauf s'il a changé depuis qu'il est affiché. */
export function forgetMemory(memory: Memory): Promise<readonly Memory[]> {
  return call(IPC_COMMANDS.forgetMemory, isMemories, { id: memory.id, shown: memory.content });
}
