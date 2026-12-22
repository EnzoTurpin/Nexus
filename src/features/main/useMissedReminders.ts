import { useCallback, useEffect, useRef, useState } from "react";

import { IpcFailure } from "../../services/ipc/IpcFailure";
import { acknowledgeMissedReminders, missedReminders } from "../../services/reminderService";
import type { MissedReminders } from "../../types/Ipc.types";

const NONE: MissedReminders = { total: 0, reminders: [] };

/**
 * Rappels manqués à montrer : lus à l'ouverture du profil, puis chaque fois que la fenêtre
 * reprend le focus (après une veille, par exemple), sans événement du cœur (ADR-0016, D7).
 * `profileId` est le profil affiché : « J'ai vu » ne vaut que pour lui.
 */
export function useMissedReminders(profileId: string) {
  const [missed, setMissed] = useState(NONE);
  const [error, setError] = useState<unknown>(null);
  const latest = useRef(0);
  const acknowledging = useRef(false);

  // Seule la dernière demande compte : une lecture lente n'écrase pas un « J'ai vu ».
  const follow = useCallback(async (request: Promise<MissedReminders>) => {
    latest.current += 1;
    const mine = latest.current;
    try {
      const value = await request;
      if (mine !== latest.current) return;
      setMissed(value);
      setError(null);
    } catch (failure) {
      if (mine !== latest.current) return;
      setError(failure);
      // Session fermée côté cœur : les textes du profil ne restent pas à l'écran.
      if (failure instanceof IpcFailure && failure.code === "NO_ACTIVE_PROFILE") setMissed(NONE);
    }
  }, []);

  useEffect(() => {
    const refresh = () => {
      if (!acknowledging.current) void follow(missedReminders());
    };
    refresh();
    window.addEventListener("focus", refresh);
    return () => {
      window.removeEventListener("focus", refresh);
    };
  }, [follow]);

  const acknowledge = useCallback(() => {
    if (acknowledging.current) return;
    acknowledging.current = true;
    const ids = missed.reminders.map((reminder) => reminder.id);
    void follow(acknowledgeMissedReminders(profileId, ids)).finally(() => {
      acknowledging.current = false;
    });
  }, [follow, missed, profileId]);

  return { missed, error, acknowledge };
}
