import { useCallback } from "react";

import { useAppContext } from "../../app/AppContext";
import { fetchEmergencyShortcutStatus } from "../../services/appService";
import { unlockProfile } from "../../services/profileService";

/**
 * Déverrouille un profil puis relit l'état du raccourci d'arrêt : le cœur retente de
 * l'enregistrer à chaque déverrouillage, et l'avertissement disparaît s'il y parvient.
 */
export type Unlock = (id: string, pin: string | null) => Promise<void>;

export function useUnlock(): Unlock {
  const { dispatch } = useAppContext();

  return useCallback(
    async (id: string, pin: string | null) => {
      const profile = await unlockProfile(id, pin);
      dispatch({ type: "profileUnlocked", profile });
      fetchEmergencyShortcutStatus().then(
        ({ registered }) => {
          dispatch({ type: "shortcutChecked", registered });
        },
        () => {
          // Le profil est bien ouvert ; seul l'état du raccourci est inconnu, et l'interface
          // le dit plutôt que d'afficher un état périmé.
          dispatch({ type: "shortcutChecked", registered: null });
        },
      );
    },
    [dispatch],
  );
}
