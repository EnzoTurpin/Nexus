import { Channel } from "@tauri-apps/api/core";

import type { TurnEvent } from "../../types/Ipc.types";
import { isTurnEvent } from "./turnEvent";

export interface TurnListener {
  /** Événement du tour, dans l'ordre d'émission. */
  readonly onEvent: (event: TurnEvent) => void;
  /**
   * Événement écarté parce qu'il n'a pas la forme du contrat : la réponse affichée peut être
   * incomplète ou une demande de confirmation manquer. Sans contenu, pour ne rien journaliser.
   */
  readonly onInvalidEvent: () => void;
}

/** Canal par lequel le cœur envoie les événements d'un tour à `listener`. */
export function turnChannel(listener: TurnListener): Channel {
  return new Channel((message) => {
    if (isTurnEvent(message)) listener.onEvent(message);
    else listener.onInvalidEvent();
  });
}
