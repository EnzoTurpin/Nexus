import { IPC_COMMANDS } from "../constants/IPC_COMMANDS";
import type {
  ActiveProfile,
  MonthlyUsage,
  ProfileSettings,
  ProfileSettingsInput,
  ProfileSummary,
} from "../types/Ipc.types";
import { call } from "./ipc/call";
import { isArrayOf, isNull, isNullable } from "./ipc/guards";
import {
  isActiveProfile,
  isMonthlyUsage,
  isProfileSettings,
  isProfileSummary,
} from "./ipc/validators";

// Profils et PIN (ADR-0013, ADR-0014). Un PIN absent s'envoie `null` : le cœur ne le redemande
// qu'au profil qui en a un.

export function listProfiles(): Promise<readonly ProfileSummary[]> {
  return call(IPC_COMMANDS.listProfiles, isArrayOf(isProfileSummary));
}

export function createProfile(
  id: string,
  displayName: string,
  pin: string | null,
): Promise<ProfileSummary> {
  return call(IPC_COMMANDS.createProfile, isProfileSummary, { id, displayName, pin });
}

export function unlockProfile(id: string, pin: string | null): Promise<ActiveProfile> {
  return call(IPC_COMMANDS.unlockProfile, isActiveProfile, { id, pin });
}

export async function lockProfile(): Promise<void> {
  await call(IPC_COMMANDS.lockProfile, isNull);
}

export function fetchActiveProfile(): Promise<ActiveProfile | null> {
  return call(IPC_COMMANDS.activeProfile, isNullable(isActiveProfile));
}

export function fetchProfileSettings(): Promise<ProfileSettings> {
  return call(IPC_COMMANDS.profileSettings, isProfileSettings);
}

/** Dépense du mois et budget du profil actif (ADR-0012). */
export function fetchMonthlyUsage(): Promise<MonthlyUsage> {
  return call(IPC_COMMANDS.monthlyUsage, isMonthlyUsage);
}

export function updateProfileSettings(
  settings: ProfileSettingsInput,
  pin: string | null,
): Promise<ProfileSettings> {
  return call(IPC_COMMANDS.updateProfileSettings, isProfileSettings, { pin, settings });
}

export async function setPin(currentPin: string | null, newPin: string): Promise<void> {
  await call(IPC_COMMANDS.setPin, isNull, { currentPin, newPin });
}

export async function clearPin(currentPin: string | null): Promise<void> {
  await call(IPC_COMMANDS.clearPin, isNull, { currentPin });
}

export async function resetPin(targetId: string, pin: string | null): Promise<void> {
  await call(IPC_COMMANDS.resetPin, isNull, { targetId, pin });
}
