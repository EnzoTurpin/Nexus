import { useCallback, useEffect, useState } from "react";

import { trackAsync } from "../../hooks/trackAsync";
import { useSettingsSetAside } from "../../hooks/useSettingsSetAside";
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

/** Une réponse en cours ou une routine dépense pendant que les réglages sont affichés. */
const USAGE_REFRESH_MS = 30_000;

/** Réglages et consommation du mois du profil ouvert, lus à l'ouverture de l'écran. */
export function useProfileSettingsData(): ProfileSettingsData {
  const setAside = useSettingsSetAside();
  const [settings, setSettings] = useState<AsyncValue<ProfileSettings>>({ status: "loading" });
  const [usage, setUsage] = useState<AsyncValue<MonthlyUsage>>({ status: "loading" });
  const [settingsAttempt, setSettingsAttempt] = useState(0);
  const [usageAttempt, setUsageAttempt] = useState(0);

  useEffect(() => trackAsync(fetchProfileSettings, setSettings), [settingsAttempt]);
  // Un tour a pu dépenser pendant que les réglages étaient mis de côté.
  useEffect(() => trackAsync(fetchMonthlyUsage, setUsage), [usageAttempt, setAside]);

  const reloadSettings = useCallback(() => {
    setSettings({ status: "loading" });
    setSettingsAttempt((count) => count + 1);
  }, []);
  const reloadUsage = useCallback(() => {
    setUsageAttempt((count) => count + 1);
  }, []);

  useEffect(() => {
    const timer = setInterval(reloadUsage, USAGE_REFRESH_MS);
    return () => {
      clearInterval(timer);
    };
  }, [reloadUsage]);

  return { settings, usage, reloadSettings, reloadUsage };
}
