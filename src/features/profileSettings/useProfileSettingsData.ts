import { useCallback, useEffect, useState } from "react";

import { fetchMonthlyUsage, fetchProfileSettings } from "../../services/profileService";
import type { AsyncValue } from "../../types/AsyncValue.types";
import type { MonthlyUsage, ProfileSettings } from "../../types/Ipc.types";

export interface ProfileSettingsData {
  readonly settings: AsyncValue<ProfileSettings>;
  readonly usage: AsyncValue<MonthlyUsage>;
  /** Relit les réglages après un échec de lecture. */
  readonly reloadSettings: () => void;
  /** Relit la consommation : après un échec, ou un budget changé qui change son état. */
  readonly reloadUsage: () => void;
}

function track<T>(load: () => Promise<T>, set: (value: AsyncValue<T>) => void): () => void {
  // Une lecture dépassée par la suivante, ou arrivée après le démontage, est ignorée.
  let current = true;
  load().then(
    (value) => {
      if (current) set({ status: "ready", value });
    },
    (error: unknown) => {
      if (current) set({ status: "error", error });
    },
  );
  return () => {
    current = false;
  };
}

/** Réglages et consommation du mois du profil ouvert, lus à l'ouverture de l'écran. */
export function useProfileSettingsData(): ProfileSettingsData {
  const [settings, setSettings] = useState<AsyncValue<ProfileSettings>>({ status: "loading" });
  const [usage, setUsage] = useState<AsyncValue<MonthlyUsage>>({ status: "loading" });
  const [settingsAttempt, setSettingsAttempt] = useState(0);
  const [usageAttempt, setUsageAttempt] = useState(0);

  useEffect(() => track(fetchProfileSettings, setSettings), [settingsAttempt]);
  useEffect(() => track(fetchMonthlyUsage, setUsage), [usageAttempt]);

  const reloadSettings = useCallback(() => {
    setSettings({ status: "loading" });
    setSettingsAttempt((count) => count + 1);
  }, []);
  const reloadUsage = useCallback(() => {
    setUsageAttempt((count) => count + 1);
  }, []);

  return { settings, usage, reloadSettings, reloadUsage };
}
