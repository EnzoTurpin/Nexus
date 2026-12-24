import { IPC_COMMANDS } from "../../../src/constants/IPC_COMMANDS";
import { MAMAN, MELVYN, VOICE_OFF } from "./fixtures";
import { answer, type Handler } from "./mockBackend";

/**
 * Cœur simulé pour un démarrage ordinaire : clé enregistrée, deux profils, aucun ouvert, et une
 * conversation vide une fois un profil ouvert.
 */
export function appBackend(overrides: Readonly<Record<string, Handler>> = {}) {
  return {
    [IPC_COMMANDS.appVersion]: answer("0.1.0"),
    [IPC_COMMANDS.apiKeyStatus]: answer({ configured: true }),
    [IPC_COMMANDS.autostartStatus]: answer({ available: true, enabled: true }),
    [IPC_COMMANDS.backupStatus]: answer({
      lastLocal: "2026-12-24",
      notSaved: [],
      folder: null,
      folderAvailable: false,
      lastInFolder: null,
    }),
    [IPC_COMMANDS.activeProfile]: answer(null),
    [IPC_COMMANDS.listProfiles]: answer([MELVYN, MAMAN]),
    [IPC_COMMANDS.conversationHistory]: answer([]),
    [IPC_COMMANDS.missedReminders]: answer({ total: 0, reminders: [] }),
    [IPC_COMMANDS.routines]: answer([]),
    [IPC_COMMANDS.voiceStatus]: answer(VOICE_OFF),
    [IPC_COMMANDS.watchVoice]: answer(null),
    [IPC_COMMANDS.daySummary]: answer({ nextReminder: null, openTasks: 0, nextTaskDue: null }),
    [IPC_COMMANDS.emergencyShortcutStatus]: answer({
      registered: true,
      shortcut: "control+alt+Escape",
    }),
    ...overrides,
  };
}
