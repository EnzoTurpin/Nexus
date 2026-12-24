import { useCallback, useEffect, useRef, useState } from "react";

import { IpcFailure } from "../../services/ipc/IpcFailure";
import { dismissRoutines, fetchRoutines } from "../../services/routineService";
import type { Routine } from "../../types/Ipc.types";

/** Une routine part au plus tard une demi-minute après son heure. */
const POLL_MS = 30_000;

const missedAmong = (routines: readonly Routine[]) =>
  routines.filter((routine) => routine.pending === "missed");

interface DueRoutinesOptions {
  /** NEXUS peut répondre ; sinon rien n'est lu, et la routine attend la fin de la réponse. */
  readonly idle: boolean;
  /** Conversation affichée : au retour des réglages, les routines ont pu changer. */
  readonly shown: boolean;
  readonly run: (routine: Routine) => void;
}

/** Lance les routines dont c'est l'heure et rend celles qui l'ont manquée (ADR-0025). */
export function useDueRoutines({ idle, shown, run }: DueRoutinesOptions) {
  const [missed, setMissed] = useState<readonly Routine[]>([]);
  const [error, setError] = useState<unknown>(null);
  // Une routine qui échoue avant d'être prise reste due : elle n'est pas relancée aussitôt.
  const lastTry = useRef(new Map<number, number>());

  const fail = useCallback((failure: unknown) => {
    setError(failure);
    // Session fermée côté cœur : les textes du profil ne restent pas à l'écran.
    if (failure instanceof IpcFailure && failure.code === "NO_ACTIVE_PROFILE") setMissed([]);
  }, []);

  const start = useCallback(
    (routine: Routine) => {
      lastTry.current.set(routine.id, Date.now());
      setMissed((current) => current.filter(({ id }) => id !== routine.id));
      run(routine);
    },
    [run],
  );

  useEffect(() => {
    if (!idle) return;
    let current = true;
    const canStart = ({ id, pending }: Routine) =>
      pending === "due" && Date.now() - (lastTry.current.get(id) ?? 0) >= POLL_MS;
    const refresh = () => {
      fetchRoutines().then(
        (routines) => {
          if (!current) return;
          setError(null);
          setMissed(missedAmong(routines));
          const due = routines.find(canStart);
          if (due !== undefined) start(due);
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
  }, [idle, shown, start, fail]);

  const dismiss = useCallback(() => {
    dismissRoutines(missed.map((routine) => routine.id)).then((routines) => {
      setMissed(missedAmong(routines));
      setError(null);
    }, fail);
  }, [missed, fail]);

  return { missed, error, dismiss, start };
}
