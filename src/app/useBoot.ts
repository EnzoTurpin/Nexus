import { type Dispatch, useCallback, useEffect, useState } from "react";

import { fetchEmergencyShortcutStatus } from "../services/appService";
import { fetchApiKeyStatus } from "../services/apiKeyService";
import { fetchActiveProfile, listProfiles } from "../services/profileService";
import type { AppAction, BootSnapshot } from "./appReducer";

/** Lit en parallèle tout ce dont l'interface a besoin pour choisir son premier écran. */
export async function loadBootSnapshot(): Promise<BootSnapshot> {
  const [apiKey, activeProfile, profiles, shortcut] = await Promise.all([
    fetchApiKeyStatus(),
    fetchActiveProfile(),
    listProfiles(),
    fetchEmergencyShortcutStatus(),
  ]);
  return { apiKey, activeProfile, profiles, shortcut };
}

/** Démarre l'interface au montage ; la fonction rendue relance le démarrage après un échec. */
export function useBoot(dispatch: Dispatch<AppAction>): () => void {
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    // Ignore une réponse arrivée après le démontage (StrictMode monte les effets deux fois).
    let active = true;
    dispatch({ type: "bootStarted" });
    loadBootSnapshot().then(
      (snapshot) => {
        if (active) dispatch({ type: "booted", snapshot });
      },
      (error: unknown) => {
        if (active) dispatch({ type: "bootFailed", error });
      },
    );
    return () => {
      active = false;
    };
  }, [dispatch, attempt]);

  return useCallback(() => {
    setAttempt((count) => count + 1);
  }, []);
}
