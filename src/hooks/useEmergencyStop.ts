import { useEffect, useRef, useState } from "react";

import { onEmergencyStop } from "../services/appService";

export type ListenStatus = "pending" | "listening" | "failed";

/**
 * Appelle `handler` à chaque arrêt d'urgence, sans attendre le cœur : l'interface ferme ses
 * demandes dès l'événement (ADR-0014). Rend l'état de l'abonnement, pour prévenir s'il a échoué.
 */
export function useEmergencyStop(handler: () => void): ListenStatus {
  const latest = useRef(handler);
  const [status, setStatus] = useState<ListenStatus>("pending");

  useEffect(() => {
    latest.current = handler;
  });

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    onEmergencyStop(() => {
      latest.current();
    }).then(
      (stop) => {
        if (active) {
          unlisten = stop;
          setStatus("listening");
        } else {
          stop();
        }
      },
      () => {
        if (active) setStatus("failed");
      },
    );
    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  return status;
}
