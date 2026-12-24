import { type Dispatch, useCallback, useEffect, useReducer, useRef, useState } from "react";

import { t } from "../../i18n/translate";
import type { TurnListener } from "../../services/ipc/turnChannel";
import { runRoutine as startRoutine } from "../../services/routineService";
import { fetchConversationHistory, sendMessage } from "../../services/turnService";
import type { Routine, TurnOutcome } from "../../types/Ipc.types";
import {
  type ConversationAction,
  type ConversationState,
  conversationReducer,
  INITIAL_CONVERSATION,
} from "./conversationReducer";

export interface Conversation {
  readonly state: ConversationState;
  /** Relit l'historique après un échec. */
  readonly reload: () => void;
  /** Envoie `text`, écrit ou dicté, et suit la réponse ; faux si le tour a échoué sur une erreur. */
  readonly send: (text: string, dictated: boolean) => Promise<boolean>;
  /** Exécute une routine et suit la réponse, comme un message. */
  readonly runRoutine: (routine: Routine) => void;
  /** Vide l'écran, une fois la nouvelle conversation ouverte par le cœur. */
  readonly clear: () => void;
}

/**
 * Conversation du profil ouvert : l'historique relu au montage, puis les messages de la
 * session, sans relire l'historique après chaque tour.
 */
export function useConversation(): Conversation {
  const [state, dispatch] = useReducer(conversationReducer, INITIAL_CONVERSATION);
  const [attempt, setAttempt] = useState(0);
  const mounted = useRef(true);

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  useEffect(() => {
    // Une lecture dépassée par la suivante (nouvel essai, double effet en StrictMode) est ignorée.
    let current = true;
    fetchConversationHistory().then(
      (entries) => {
        if (current) dispatch({ type: "historyLoaded", entries });
      },
      (error: unknown) => {
        if (current) dispatch({ type: "historyFailed", error });
      },
    );
    return () => {
      current = false;
    };
  }, [attempt]);

  const reload = useCallback(() => {
    dispatch({ type: "historyRequested" });
    setAttempt((count) => count + 1);
  }, []);

  // L'écran se démonte au verrouillage, et le cœur annule alors le tour en cours et l'attend :
  // ce qui arrive ensuite de ce tour ne concerne plus aucun écran.
  const show = useCallback((action: ConversationAction) => {
    if (mounted.current) dispatch(action);
  }, []);

  const send = useCallback(
    (text: string, dictated: boolean) =>
      runTurn(show, text, (listener) => sendMessage(text, dictated, listener)),
    [show],
  );

  const runRoutine = useCallback(
    ({ id, text }: Routine) => {
      // L'échec du tour est montré sous la conversation.
      void runTurn(show, t("routines.message", { text }), (listener) => startRoutine(id, listener));
    },
    [show],
  );

  const clear = useCallback(() => {
    dispatch({ type: "conversationCleared" });
  }, []);

  return { state, reload, send, runRoutine, clear };
}

async function runTurn(
  dispatch: Dispatch<ConversationAction>,
  text: string,
  start: (listener: TurnListener) => Promise<TurnOutcome>,
): Promise<boolean> {
  dispatch({ type: "turnStarted", text, at: new Date().toISOString() });
  try {
    const outcome = await start({
      onEvent: (event) => {
        dispatch({ type: "turnEvent", event });
      },
      onInvalidEvent: () => {
        dispatch({ type: "invalidEvent" });
      },
    });
    dispatch({ type: "turnEnded", outcome, at: new Date().toISOString() });
    return true;
  } catch (error: unknown) {
    dispatch({ type: "turnFailed", error, at: new Date().toISOString() });
    return false;
  }
}
