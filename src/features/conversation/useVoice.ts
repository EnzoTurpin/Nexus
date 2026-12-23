import { useEffect, useRef, useState } from "react";

import { useAppContext } from "../../app/AppContext";
import type { TranslationKey } from "../../i18n/fr";
import {
  cancelListening,
  fetchVoiceStatus,
  finishListening,
  pauseWaking,
  startListening,
  stopSpeaking,
  watchVoice,
} from "../../services/voiceService";
import type { VoiceEvent, WakeState } from "../../types/Ipc.types";

const DOWNLOAD_POLL_MS = 2000;

export type VoicePhase = "idle" | "opening" | "listening" | "writing";

export interface Voice {
  /** Le profil peut parler : voix activée et fichiers présents. */
  readonly ready: boolean;
  /** Le raccourci clavier répond. */
  readonly shortcut: boolean;
  readonly phase: VoicePhase;
  /** NEXUS lit sa réponse à voix haute. */
  readonly speaking: boolean;
  /** Micro de l'appel « Nexus ». */
  readonly wake: WakeState;
  /** Pourquoi la dernière écoute n'a rien donné. */
  readonly notice: TranslationKey | null;
  readonly error: unknown;
  readonly start: () => void;
  readonly finish: () => void;
  readonly cancel: () => void;
  /** Fait taire NEXUS. */
  readonly silence: () => void;
  /** Ferme le micro de l'appel « Nexus », ou le rouvre. */
  readonly pauseWake: (paused: boolean) => void;
}

/** Voix de la conversation ; `onHeard` reçoit chaque texte entendu, du bouton ou du raccourci. */
export function useVoice(onHeard: (text: string, cutShort: boolean) => void): Voice {
  const [phase, setPhase] = useState<VoicePhase>("idle");
  const [notice, setNotice] = useState<TranslationKey | null>(null);
  const [error, setError] = useState<unknown>(null);
  const { speaking, failure, silence, onReading } = useReading(setError);
  const { wake, setWake, pauseWake } = useWake(setError);
  const availability = useAvailability(phase !== "idle", setError);
  const onEvent = (event: VoiceEvent) => {
    if (isReading(event)) {
      onReading(event);
      return;
    }
    if (event.kind === "waking") {
      setWake(event.state);
      return;
    }
    onReading(null);
    setNotice(event.kind === "stopped" ? `voice.stopped.${event.reason}` : null);
    setError(event.kind === "failed" ? { code: event.code } : null);
    setPhase(phaseAfter(event));
    if (event.kind === "heard") onHeard(event.text, event.cutShort);
  };
  useVoiceEvents(onEvent, setError);

  const controls = useControls(phase, (failure) => {
    setPhase("idle");
    setError(failure);
  });

  return {
    ...availability,
    phase,
    speaking,
    notice,
    error: error ?? failure,
    ...controls,
    silence,
    wake,
    pauseWake,
  };
}

/** Ouvre, termine ou annule une écoute. */
function useControls(phase: VoicePhase, onFailure: (error: unknown) => void) {
  const starting = useRef<Promise<void>>(Promise.resolve());

  // Une fin demandée avant que l'écoute ne commence doit la suivre, sinon le micro resterait ouvert.
  const afterStart = async (action: () => Promise<void>) => {
    if (phase === "idle") await Promise.allSettled([starting.current]);
    await action();
  };

  return {
    start: () => {
      starting.current = startListening();
      starting.current.catch(onFailure);
    },
    finish: () => {
      afterStart(finishListening).catch(onFailure);
    },
    cancel: () => {
      afterStart(cancelListening).catch(onFailure);
    },
  };
}

/** Micro de l'appel « Nexus » : son état, et de quoi le fermer ou le rouvrir. */
function useWake(onFailure: (error: unknown) => void) {
  const [wake, setWake] = useState<WakeState>("off");
  const pauseWake = (paused: boolean) => {
    pauseWaking(paused).catch(onFailure);
  };
  return { wake, setWake, pauseWake };
}

type ReadingEvent = Extract<VoiceEvent, { readonly kind: "speaking" | "speechFailed" }>;

/** La lecture a son propre cours : ses étapes ne changent rien à une écoute. */
function isReading(event: VoiceEvent): event is ReadingEvent {
  return event.kind === "speaking" || event.kind === "speechFailed";
}

/** Lecture de la réponse à voix haute, et de quoi la faire taire. */
function useReading(onFailure: (error: unknown) => void) {
  const { state, dispatch } = useAppContext();
  const [speaking, setSpeaking] = useState(false);
  const failure = state.speechFailure === null ? null : { code: state.speechFailure };
  // Une écoute (`null`) ou une nouvelle lecture efface l'échec précédent.
  const onReading = (event: ReadingEvent | null) => {
    if (event?.kind === "speaking") setSpeaking(event.active);
    if (event?.kind === "speechFailed") dispatch({ type: "speechChecked", failure: event.code });
    else if (event === null || event.active) dispatch({ type: "speechChecked", failure: null });
  };
  const silence = () => {
    stopSpeaking().catch(onFailure);
  };
  return { speaking, failure, silence, onReading };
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

/** Dit à toute l'interface que le micro est ouvert, pour les boîtes modales. */
export function useSharedMicrophone(open: boolean) {
  const { dispatch } = useAppContext();
  useEffect(() => {
    if (!open) return;
    dispatch({ type: "microphoneChanged", open: true });
    return () => {
      dispatch({ type: "microphoneChanged", open: false });
    };
  }, [open, dispatch]);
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
      if (!isReading(event) && event.kind !== "waking") setOpen(phaseAfter(event) !== "idle");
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
