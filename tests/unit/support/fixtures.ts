import type { BootSnapshot } from "../../../src/app/appReducer";
import type { ActiveProfile, ProfileSettings, ProfileSummary } from "../../../src/types/Ipc.types";

export const MELVYN: ProfileSummary = { id: "melvyn", displayName: "Melvyn", hasPin: false };
export const MAMAN: ProfileSummary = { id: "maman", displayName: "Maman", hasPin: true };

export const ACTIVE_MELVYN: ActiveProfile = { ...MELVYN, pinResets: [] };

export const SETTINGS: ProfileSettings = {
  displayName: "Melvyn",
  autonomy: "cautious",
  capabilities: ["memory", "organization"],
  monthlyBudgetMicros: 15_000_000,
  hasPin: false,
  pinResets: [],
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
