import { IPC_COMMANDS } from "../constants/IPC_COMMANDS";
import type { ApiKeyStatus } from "../types/Ipc.types";
import { call } from "./ipc/call";
import { isNull } from "./ipc/guards";
import { isApiKeyStatus } from "./ipc/validators";

// Clé d'API commune aux profils, gardée par le Gestionnaire d'identifiants Windows (ADR-0008).

export function fetchApiKeyStatus(): Promise<ApiKeyStatus> {
  return call(IPC_COMMANDS.apiKeyStatus, isApiKeyStatus);
}

/** Enregistre ou remplace la clé ; ni profil ni PIN ne sont demandés (amendement de l'ADR-0014). */
export async function setApiKey(key: string): Promise<void> {
  await call(IPC_COMMANDS.setApiKey, isNull, { key });
}

export async function deleteApiKey(): Promise<void> {
  await call(IPC_COMMANDS.deleteApiKey, isNull);
}
