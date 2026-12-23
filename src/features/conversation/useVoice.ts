import { useCallback, useEffect, useRef, useState } from "react";

import { useAppContext } from "../../app/AppContext";
import type { TranslationKey } from "../../i18n/fr";
import {
  cancelListening,
  fetchVoiceStatus,
  finishListening,
  startListening,
  watchVoice,
} from "../../services/voiceService";
import type { VoiceEvent } from "../../types/Ipc.types";

const DOWNLOAD_POLL_MS = 2000;

export type VoicePhase = "idle" | "opening" | "listening" | "writing";

export interface Voice {
  /** Le profil peut parler : voix activée et fichiers présents. */
  readonly ready: boolean;
  /** Le raccourci clavier répond. */
  readonly shortcut: boolean;
  readonly phase: VoicePhase;
  /** Pourquoi la dernière écoute n'a rien donné. */
  readonly notice: TranslationKey | null;
  readonly error: unknown;
  readonly start: () => void;
  readonly finish: () => void;
  readonly cancel: () => void;
}

/** Voix de la conversation ; `onHeard` reçoit chaque texte entendu, du bouton ou du raccourci. */
export function useVoice(onHeard: (text: string, cutShort: boolean) => void): Voice {
  const [phase, setPhase] = useState<VoicePhase>("idle");
  const [notice, setNotice] = useState<TranslationKey | null>(null);
  const [error, setError] = useState<unknown>(null);
  const availability = useAvailability(phase !== "idle", setError);
  const starting = useRef<Promise<void>>(Promise.resolve());

  const onEvent = (event: VoiceEvent) => {
    setNotice(event.kind === "stopped" ? `voice.stopped.${event.reason}` : null);
    setError(event.kind === "failed" ? { code: event.code } : null);
    setPhase(phaseAfter(event));
    if (event.kind === "heard") onHeard(event.text, event.cutShort);
  };
  useVoiceEvents(onEvent, setError);

  const run = useCallback((action: () => Promise<void>) => {
    action().catch((failure: unknown) => {
      setPhase("idle");
      setError(failure);
    });
  }, []);

  // Une fin demandée avant que l'écoute ne commence doit la suivre, sinon le micro resterait ouvert.
  const afterStart = (action: () => Promise<void>) => {
    run(async () => {
      if (phase === "idle") await Promise.allSettled([starting.current]);
      await action();
    });
  };

  return {
    ...availability,
    phase,
    notice,
    error,
    start: () => {
      starting.current = startListening();
      run(() => starting.current);
    },
    finish: () => {
      afterStart(finishListening);
    },
    cancel: () => {
      afterStart(cancelListening);
    },
  };
}

function phaseAfter(event: VoiceEvent): VoicePhase {
  switch (event.kind) {
    case "opening":
    case "listening":
    case "writing":
      return event.kind;
    default:
      return "idle";
  }
}

/** Suit les écoutes, et ramène à la conversation : le témoin du micro doit être visible. */
function useVoiceEvents(handler: (event: VoiceEvent) => void, onFailure: (error: unknown) => void) {
  const { state, dispatch } = useAppContext();
  const latest = useRef(handler);
  const shown = state.screen.name !== "main" || state.screen.view === "chat";
  const [open, setOpen] = useState(false);

  useEffect(() => {
    latest.current = handler;
  });

  useEffect(() => {
    let current = true;
    watchVoice((event) => {
      if (!current) return;
      setOpen(phaseAfter(event) !== "idle");
      latest.current(event);
    }).catch((error: unknown) => {
      if (current) onFailure(error);
    });
    return () => {
      current = false;
    };
  }, [onFailure]);

  useEffect(() => {
    if (open && !shown) dispatch({ type: "viewChanged", view: "chat" });
  }, [open, shown, dispatch]);
}

/**
 * Relue au retour des réglages, où la voix a pu changer, au début d'une écoute, et pendant un
 * téléchargement pour montrer le bouton dès qu'il finit.
 */
function useAvailability(open: boolean, onFailure: (error: unknown) => void) {
  const { state } = useAppContext();
  const view = state.screen.name === "main" ? state.screen.view : null;
  const [available, setAvailable] = useState({ ready: false, shortcut: false });

  useEffect(() => {
    let current = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const read = () => {
      fetchVoiceStatus().then(
        ({ enabled, installed, shortcut, receivedBytes }) => {
          if (!current) return;
          setAvailable({ ready: enabled && installed, shortcut });
          if (receivedBytes !== null) timer = setTimeout(read, DOWNLOAD_POLL_MS);
        },
        (error: unknown) => {
          if (current) onFailure(error);
        },
      );
    };
    read();
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [view, open, onFailure]);

  return available;
}
