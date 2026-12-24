import { IPC_COMMANDS } from "../constants/IPC_COMMANDS";
import type { BackupStatus } from "../types/Ipc.types";
import { call } from "./ipc/call";
import { isNullable } from "./ipc/guards";
import { isBackupStatus } from "./ipc/validators";

// Sauvegardes (ADR-0024) : NEXUS les fait seul, l'interface montre les dernières.

export function fetchBackupStatus(): Promise<BackupStatus> {
  return call(IPC_COMMANDS.backupStatus, isBackupStatus);
}

/** Ouvre la fenêtre de choix de Windows ; `null` si l'utilisateur la ferme. */
export function chooseBackupFolder(): Promise<BackupStatus | null> {
  return call(IPC_COMMANDS.chooseBackupFolder, isNullable(isBackupStatus));
}

/** Arrête la seconde copie ; ce qui est déjà sur le disque y reste. */
export function forgetBackupFolder(): Promise<BackupStatus> {
  return call(IPC_COMMANDS.forgetBackupFolder, isBackupStatus);
}
