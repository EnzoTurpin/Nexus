import { type Dispatch, useCallback, useEffect, useReducer, useRef, useState } from "react";

import { fetchConversationHistory, sendMessage } from "../../services/turnService";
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
  const send = useCallback(
    (text: string, dictated: boolean) =>
      runTurn(
        (action) => {
          if (mounted.current) dispatch(action);
        },
        text,
        dictated,
      ),
    [],
  );

  const clear = useCallback(() => {
    dispatch({ type: "conversationCleared" });
  }, []);

  return { state, reload, send, clear };
}

async function runTurn(
  dispatch: Dispatch<ConversationAction>,
  text: string,
  dictated: boolean,
): Promise<boolean> {
  dispatch({ type: "turnStarted", text, at: new Date().toISOString() });
  try {
    const outcome = await sendMessage(text, dictated, {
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
