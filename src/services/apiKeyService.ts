import { IPC_COMMANDS } from "../constants/IPC_COMMANDS";
import type { ApiKeyStatus } from "../types/Ipc.types";
import { call } from "./ipc/call";
import { isNull } from "./ipc/guards";
import { isApiKeyStatus } from "./ipc/validators";

// Clé d'API commune aux profils, gardée par le Gestionnaire d'identifiants Windows (ADR-0008).

export function fetchApiKeyStatus(): Promise<ApiKeyStatus> {
  return call(IPC_COMMANDS.apiKeyStatus, isApiKeyStatus);
}

/** Enregistre la clé ; le PIN du profil actif n'est exigé que pour remplacer une clé existante. */
export async function setApiKey(key: string, pin: string | null): Promise<void> {
  await call(IPC_COMMANDS.setApiKey, isNull, { key, pin });
}

export async function deleteApiKey(pin: string | null): Promise<void> {
  await call(IPC_COMMANDS.deleteApiKey, isNull, { pin });
}
