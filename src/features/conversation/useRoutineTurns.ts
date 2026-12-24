import { type RefObject, useCallback, useRef } from "react";

import type { Routine } from "../../types/Ipc.types";
import { useDueRoutines } from "../routines/useDueRoutines";

/** « Envoyer » vient de devenir « Arrêter » sous le curseur : le clic visait encore l'envoi. */
const STOP_GUARD_MS = 1_000;

interface RoutineTurnsOptions {
  readonly idle: boolean;
  readonly shown: boolean;
  readonly runRoutine: (routine: Routine) => void;
  readonly area: RefObject<HTMLElement | null>;
}

/** Routines de la conversation : départ à l'heure, ou au choix de l'utilisateur si elle est passée. */
export function useRoutineTurns({ idle, shown, runRoutine, area }: RoutineTurnsOptions) {
  const startedAt = useRef(0);
  const run = useCallback(
    (routine: Routine) => {
      startedAt.current = Date.now();
      runRoutine(routine);
    },
    [runRoutine],
  );
  const { missed, error, dismiss, start } = useDueRoutines({ idle, shown, run });

  // Le bouton pressé disparaît avec sa ligne : le focus va à la conversation, où la réponse s'écrit.
  const launch = (routine: Routine) => {
    area.current?.focus();
    start(routine);
  };

  const justStarted = () => Date.now() - startedAt.current < STOP_GUARD_MS;

  return { missed, error, dismiss, launch, justStarted };
}
