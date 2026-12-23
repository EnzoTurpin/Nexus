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
  totalBytes: 671_607_391,
  receivedBytes: null,
  failure: null,
};

/** Voix prête à servir. */
export const VOICE_READY: VoiceStatus = {
  ...VOICE_OFF,
  enabled: true,
  installed: true,
  shortcut: true,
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
