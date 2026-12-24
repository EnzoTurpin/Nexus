import { IPC_COMMANDS } from "../constants/IPC_COMMANDS";
import type { BackupCopy, BackupStatus } from "../types/Ipc.types";
import { call } from "./ipc/call";
import { isArrayOf, isNull, isNullable } from "./ipc/guards";
import { isBackupCopy, isBackupStatus } from "./ipc/validators";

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

/** Copies d'un profil, sur ce PC puis dans le dossier choisi, la plus récente d'abord. */
export function fetchProfileBackups(id: string): Promise<readonly BackupCopy[]> {
  return call(IPC_COMMANDS.profileBackups, isArrayOf(isBackupCopy), { id });
}

/** Remplace les données d'un profil par une copie ; l'état remplacé est gardé 7 jours. */
export async function restoreProfile(
  id: string,
  copy: BackupCopy,
  pin: string | null,
): Promise<void> {
  await call(IPC_COMMANDS.restoreProfile, isNull, { id, copy, pin });
}
