import { useCallback, useEffect, useState } from "react";

import { IpcFailure } from "../../services/ipc/IpcFailure";
import { dismissRoutines, fetchRoutines } from "../../services/routineService";
import type { Routine } from "../../types/Ipc.types";

/** Une routine part au plus tard une demi-minute après son heure. */
const POLL_MS = 30_000;

const missedAmong = (routines: readonly Routine[]) =>
  routines.filter((routine) => routine.pending === "missed");

/**
 * Lance les routines dont c'est l'heure et rend celles qui l'ont manquée (ADR-0025). Rien n'est lu
 * tant que NEXUS est occupé (`idle` faux) : la routine attend la fin de la réponse.
 */
export function useDueRoutines(idle: boolean, run: (routine: Routine) => void) {
  const [missed, setMissed] = useState<readonly Routine[]>([]);
  const [error, setError] = useState<unknown>(null);

  const fail = useCallback((failure: unknown) => {
    setError(failure);
    // Session fermée côté cœur : les textes du profil ne restent pas à l'écran.
    if (failure instanceof IpcFailure && failure.code === "NO_ACTIVE_PROFILE") setMissed([]);
  }, []);

  useEffect(() => {
    if (!idle) return;
    let current = true;
    const refresh = () => {
      fetchRoutines().then(
        (routines) => {
          if (!current) return;
          setError(null);
          setMissed(missedAmong(routines));
          const due = routines.find((routine) => routine.pending === "due");
          if (due !== undefined) run(due);
        },
        (failure: unknown) => {
          if (current) fail(failure);
        },
      );
    };
    refresh();
    const timer = window.setInterval(refresh, POLL_MS);
    return () => {
      current = false;
      window.clearInterval(timer);
    };
  }, [idle, run, fail]);

  const dismiss = useCallback(() => {
    dismissRoutines(missed.map((routine) => routine.id)).then((routines) => {
      setMissed(missedAmong(routines));
      setError(null);
    }, fail);
  }, [missed, fail]);

  return { missed, error, dismiss };
}
