import type {
  Autonomy,
  BudgetStatus,
  Capability,
  ConfirmationAction,
  ConfirmationClosedReason,
  HistoryRole,
  IpcErrorCode,
  RestartReason,
  RiskLevel,
  StepStatus,
  TurnOutcome,
  VoiceStopReason,
  WakeState,
  WindowGesture,
} from "../types/Ipc.types";

// Valeurs énumérées du contrat IPC, pour valider à l'exécution ce qui arrive du cœur Rust.
// `satisfies` garde chaque liste alignée sur son type ; `tests/unit/ipcValues.test.ts` vérifie
// qu'aucune valeur ne manque.

export const AUTONOMIES = ["cautious", "free"] as const satisfies readonly Autonomy[];

export const BUDGET_STATUSES = [
  "under",
  "alert",
  "exhausted",
] as const satisfies readonly BudgetStatus[];

export const HISTORY_ROLES = ["user", "assistant"] as const satisfies readonly HistoryRole[];

export const CAPABILITIES = [
  "memory",
  "organization",
  "files",
  "applications",
  "web",
  "screen",
  "input",
] as const satisfies readonly Capability[];

export const RISK_LEVELS = [
  "read",
  "reversible",
  "sensitive",
  "critical",
] as const satisfies readonly RiskLevel[];

export const TURN_OUTCOMES = [
  "completed",
  "truncated",
  "refused",
  "cancelled",
  "toolLimitReached",
  "taskCapReached",
  "routineCapReached",
  "routineRefused",
] as const satisfies readonly TurnOutcome[];

export const STEP_STATUSES = [
  "todo",
  "doing",
  "done",
  "dropped",
] as const satisfies readonly StepStatus[];

export const CLOSED_REASONS = [
  "answered",
  "expired",
  "cancelled",
] as const satisfies readonly ConfirmationClosedReason[];

export const RESTART_REASONS = [
  "compactionFailed",
  "historyUnreadable",
] as const satisfies readonly RestartReason[];

export const VOICE_STOP_REASONS = [
  "tooShort",
  "nothingHeard",
  "cancelled",
] as const satisfies readonly VoiceStopReason[];

export const WAKE_STATES = [
  "off",
  "listening",
  "attentive",
  "paused",
] as const satisfies readonly WakeState[];

export const WINDOW_GESTURES = [
  "click",
  "scroll",
  "press",
  "write",
] as const satisfies readonly WindowGesture[];

export const CONFIRMATION_ACTIONS = [
  "tools.memory.remember",
  "tools.memory.forget",
  "tools.memory.search",
  "tools.memory.update",
  "tools.notes.create",
  "tools.notes.search",
  "tools.notes.update",
  "tools.notes.delete",
  "tools.tasks.add",
  "tools.tasks.list",
  "tools.tasks.complete",
  "tools.tasks.reopen",
  "tools.tasks.update",
  "tools.tasks.delete",
  "tools.reminders.set",
  "tools.reminders.list",
  "tools.reminders.cancel",
  "tools.apps.search",
  "tools.apps.open",
  "tools.files.list",
  "tools.files.search",
  "tools.files.read",
  "tools.files.createFolder",
  "tools.files.createFile",
  "tools.files.move",
  "tools.files.moveFolder",
  "tools.files.append",
  "tools.files.edit",
  "tools.files.trashFile",
  "tools.files.trashFolder",
  "tools.web.search",
  "tools.web.readPage",
  "tools.screen.look",
  "tools.control.use",
  "tools.control.click",
  "tools.control.scroll",
  "tools.control.press",
  "tools.control.write",
  "tools.control.extend",
  "tools.control.visit",
] as const satisfies readonly ConfirmationAction[];

export const IPC_ERROR_CODES = [
  "NO_ACTIVE_PROFILE",
  "TURN_IN_PROGRESS",
  "EMPTY_MESSAGE",
  "MESSAGE_TOO_LONG",
  "PIN_REJECTED",
  "PIN_LOCKED",
  "INVALID_PIN_FORMAT",
  "CANNOT_RESET_OWN_PIN",
  "NO_PIN_TO_RESET",
  "INVALID_PROFILE_ID",
  "INVALID_DISPLAY_NAME",
  "UNKNOWN_CAPABILITY",
  "UNAVAILABLE_CAPABILITY",
  "UNKNOWN_AUTONOMY",
  "INVALID_BUDGET",
  "PROFILE_NOT_FOUND",
  "PROFILE_ALREADY_EXISTS",
  "DISPLAY_NAME_TAKEN",
  "DATA_TOO_NEW",
  "API_KEY_MISSING",
  "INVALID_API_KEY_FORMAT",
  "PROFILE_OPEN",
  "CONFIRMATION_UNKNOWN",
  "BUDGET_EXHAUSTED",
  "INVALID_API_KEY",
  "CREDIT_EXHAUSTED",
  "RATE_LIMITED",
  "OVERLOADED",
  "NETWORK",
  "TIMEOUT",
  "API_ERROR",
  "KEYRING_UNAVAILABLE",
  "AUTOSTART_UNAVAILABLE",
  "UNKNOWN_APPLICATION",
  "INVALID_SITE",
  "INVALID_MEMORY",
  "MEMORY_NOT_FOUND",
  "MEMORY_CHANGED",
  "INVALID_ROUTINE",
  "TOO_MANY_ROUTINES",
  "ROUTINE_NOT_DUE",
  "ROUTINE_NOT_FOUND",
  "APPLICATIONS_UNAVAILABLE",
  "FOLDER_REFUSED",
  "BACKUP_FOLDER_REFUSED",
  "BACKUP_MISSING",
  "BACKUP_DAMAGED",
  "PROFILE_DATA_MISSING",
  "FOLDER_ALREADY_ALLOWED",
  "FOLDER_CHOICE_EXPIRED",
  "TOO_MANY_FOLDERS",
  "FOLDER_UNAVAILABLE",
  "UNKNOWN_LINK",
  "LINK_UNAVAILABLE",
  "VOICE_DISABLED",
  "VOICE_NOT_INSTALLED",
  "MICROPHONE_UNAVAILABLE",
  "MICROPHONE_DENIED",
  "SPEECH_UNAVAILABLE",
  "LOUDSPEAKER_UNAVAILABLE",
  "READING_FAILED",
  "VOICE_DOWNLOAD_FAILED",
  "VOICE_DISK_FAILED",
  "STORAGE",
  "INTERNAL",
] as const satisfies readonly IpcErrorCode[];

export const BACKUP_PLACES = ["computer", "folder"] as const;
