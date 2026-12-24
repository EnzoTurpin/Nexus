import {
  AUTONOMIES,
  BACKUP_PLACES,
  BUDGET_STATUSES,
  CAPABILITIES,
  HISTORY_ROLES,
  TURN_OUTCOMES,
} from "../../constants/IPC_VALUES";
import type {
  ActiveProfile,
  AllowedFolder,
  ApiKeyStatus,
  Application,
  AutostartStatus,
  BackupCopy,
  BackupStatus,
  DaySummary,
  EmergencyShortcutStatus,
  HistoryEntry,
  MissedReminder,
  MissedReminders,
  MonthlyUsage,
  NextReminder,
  PinReset,
  ProfileSettings,
  ProfileSummary,
  Memory,
  Routine,
  TurnOutcome,
} from "../../types/Ipc.types";
import { hasFields, isArrayOf, isBoolean, isCount, isNullable, isOneOf, isString } from "./guards";

// Gardes des réponses du contrat IPC (`crates/nexus-session/src/ipc/profile.rs`).

const PROFILE_SUMMARY_FIELDS = { id: isString, displayName: isString, hasPin: isBoolean };

export function isProfileSummary(value: unknown): value is ProfileSummary {
  return hasFields(value, PROFILE_SUMMARY_FIELDS);
}

export function isHistoryEntry(value: unknown): value is HistoryEntry {
  return hasFields(value, {
    seq: isCount,
    role: isOneOf(HISTORY_ROLES),
    at: isString,
    text: isString,
    truncated: isBoolean,
  });
}

export function isApplication(value: unknown): value is Application {
  return hasFields(value, {
    id: isString,
    name: isString,
    selected: isBoolean,
    available: isBoolean,
    program: isNullable(isString),
    hasArguments: isBoolean,
  });
}

export function isAllowedFolder(value: unknown): value is AllowedFolder {
  return hasFields(value, { id: isCount, path: isString, available: isBoolean });
}

function isMissedReminder(value: unknown): value is MissedReminder {
  return hasFields(value, { id: isCount, text: isString, dueAt: isString });
}

export function isMissedReminders(value: unknown): value is MissedReminders {
  return hasFields(value, { total: isCount, reminders: isArrayOf(isMissedReminder) });
}

export function isMemory(value: unknown): value is Memory {
  return hasFields(value, {
    id: isCount,
    content: isString,
    updatedAt: isString,
    writer: isNullable(isOneOf(["conversation", "routine", "user"])),
    outside: isArrayOf(isOneOf(["file", "web", "screen"])),
    group: isNullable(isCount),
  });
}

export function isRoutine(value: unknown): value is Routine {
  return hasFields(value, {
    id: isCount,
    text: isString,
    days: isCount,
    minute: isCount,
    capMicros: isCount,
    active: isBoolean,
    pending: isNullable(isOneOf(["due", "missed"])),
  });
}

function isNextReminder(value: unknown): value is NextReminder {
  return hasFields(value, { text: isString, dueAt: isString });
}

export function isDaySummary(value: unknown): value is DaySummary {
  return hasFields(value, {
    nextReminder: isNullable(isNextReminder),
    openTasks: isCount,
    nextTaskDue: isNullable(isString),
  });
}

export function isPinReset(value: unknown): value is PinReset {
  return hasFields(value, { resetBy: isString, at: isString });
}

export function isActiveProfile(value: unknown): value is ActiveProfile {
  return hasFields(value, { ...PROFILE_SUMMARY_FIELDS, pinResets: isArrayOf(isPinReset) });
}

export function isProfileSettings(value: unknown): value is ProfileSettings {
  return hasFields(value, {
    displayName: isString,
    autonomy: isOneOf(AUTONOMIES),
    capabilities: isArrayOf(isOneOf(CAPABILITIES)),
    // Un budget au-delà de 2^53 micro-dollars serait arrondi par JavaScript : refusé en INTERNAL.
    monthlyBudgetMicros: isNullable(isCount),
    hasPin: isBoolean,
    pinResets: isArrayOf(isPinReset),
  });
}

const isMonth = (value: unknown): value is number => isCount(value) && value >= 1 && value <= 12;

export function isMonthlyUsage(value: unknown): value is MonthlyUsage {
  return hasFields(value, {
    year: isCount,
    month: isMonth,
    spentMicros: isCount,
    budgetMicros: isNullable(isCount),
    status: isOneOf(BUDGET_STATUSES),
  });
}

export function isApiKeyStatus(value: unknown): value is ApiKeyStatus {
  return hasFields(value, { configured: isBoolean });
}

export function isAutostartStatus(value: unknown): value is AutostartStatus {
  return hasFields(value, { available: isBoolean, enabled: isBoolean });
}

export function isBackupCopy(value: unknown): value is BackupCopy {
  return hasFields(value, {
    place: isOneOf(BACKUP_PLACES),
    installation: isNullable(isString),
    day: isString,
  });
}

export function isBackupStatus(value: unknown): value is BackupStatus {
  return hasFields(value, {
    lastLocal: isNullable(isString),
    notSaved: isArrayOf(isString),
    folder: isNullable(isString),
    folderAvailable: isBoolean,
    lastInFolder: isNullable(isString),
  });
}

export function isEmergencyShortcutStatus(value: unknown): value is EmergencyShortcutStatus {
  return hasFields(value, { registered: isBoolean, shortcut: isString });
}

export const isTurnOutcome = isOneOf<TurnOutcome>(TURN_OUTCOMES);
