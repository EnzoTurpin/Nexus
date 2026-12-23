import type { BootSnapshot } from "../../../src/app/appReducer";
import type {
  ActiveProfile,
  MonthlyUsage,
  ProfileSettings,
  ProfileSummary,
  VoiceStatus,
} from "../../../src/types/Ipc.types";

export const MELVYN: ProfileSummary = { id: "melvyn", displayName: "Melvyn", hasPin: false };
export const MAMAN: ProfileSummary = { id: "maman", displayName: "Maman", hasPin: true };

export const ACTIVE_MELVYN: ActiveProfile = { ...MELVYN, pinResets: [] };

/** Décembre 2026 : 9 $ dépensés sur 15 $, sous le seuil d'alerte. */
export const USAGE: MonthlyUsage = {
  year: 2026,
  month: 12,
  spentMicros: 9_000_000,
  budgetMicros: 15_000_000,
  status: "under",
};

export const SETTINGS: ProfileSettings = {
  displayName: "Melvyn",
  autonomy: "cautious",
  capabilities: ["memory", "organization"],
  monthlyBudgetMicros: 15_000_000,
  hasPin: false,
  pinResets: [],
};

/** Voix jamais activée, fichiers absents. */
export const VOICE_OFF: VoiceStatus = {
  enabled: false,
  installed: false,
  shortcut: false,
  speech: { enabled: true, voice: 9, installed: false },
  wake: { enabled: false, installed: false },
  totalBytes: 816_903_159,
  missingBytes: 816_903_159,
  receivedBytes: null,
  failure: null,
};

/** Voix prête à servir. */
export const VOICE_READY: VoiceStatus = {
  ...VOICE_OFF,
  enabled: true,
  installed: true,
  shortcut: true,
  speech: { enabled: true, voice: 9, installed: true },
  wake: { enabled: false, installed: true },
  missingBytes: 0,
};

export function snapshot(overrides: Partial<BootSnapshot> = {}): BootSnapshot {
  return {
    apiKey: { configured: true },
    activeProfile: null,
    profiles: [MELVYN, MAMAN],
    shortcut: { registered: true, shortcut: "control+alt+Escape" },
    ...overrides,
  };
}
