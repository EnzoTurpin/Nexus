import { type SubmitEvent, useCallback, useEffect, useRef, useState } from "react";

import { useAsyncAction } from "../../hooks/useAsyncAction";
import {
  cancelVoiceInstallation,
  fetchVoiceStatus,
  installVoice,
  setVoiceEnabled,
} from "../../services/voiceService";
import type { VoiceStatus } from "../../types/Ipc.types";
import { ownPin } from "./pinDraft";
import { usePinEntry } from "./usePinEntry";

const POLL_MS = 1000;

/** Voix du profil : activation avec le PIN, puis téléchargement suivi chaque seconde. */
export function useVoiceForm(initial: VoiceStatus, hasPin: boolean) {
  const { status, refresh } = useVoiceStatus(initial);

  // L'échec du téléchargement est gardé par le cœur : l'état relu le montre, même plus tard.
  const install = useCallback(async () => {
    try {
      await installVoice();
    } finally {
      await refresh();
    }
  }, [refresh]);
  const download = useAsyncAction(install);
  const startDownload = download.run;
  const pollError = usePolling(download.pending || status.receivedBytes !== null, refresh);
  const change = useCallback(
    async (enabled: boolean, pin: string | null) => {
      await setVoiceEnabled(enabled, pin);
      const updated = await refresh();
      if (enabled && updated.missingBytes > 0) startDownload();
    },
    [refresh, startDownload],
  );
  const action = useAsyncAction(change);
  const stop = useAsyncAction(cancelVoiceInstallation);
  const pin = usePinEntry(hasPin, action.error);

  const submit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (action.pending || pin.isMissing()) return;
    // Le PIN ne reste pas dans le formulaire une fois envoyé.
    pin.clear();
    action.run(!status.enabled, ownPin(pin.value, hasPin));
  };

  // Un échec gardé par le cœur s'affiche déjà près du bouton de téléchargement.
  const downloadError = status.failure === null ? download.error : null;
  const error = action.error ?? downloadError ?? stop.error ?? pollError;
  return {
    status,
    pin,
    action: { pending: action.pending, error },
    submit,
    download: startDownload,
    stopDownload: stop.run,
    refresh,
  };
}

/** État de la voix, remplacé à chaque relecture. */
function useVoiceStatus(initial: VoiceStatus) {
  const [status, setStatus] = useState(initial);
  const mounted = useRef(true);

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  const refresh = useCallback(async () => {
    const updated = await fetchVoiceStatus();
    if (mounted.current) setStatus(updated);
    return updated;
  }, []);

  return { status, refresh };
}

/** Appelle `refresh` chaque seconde tant que `active` ; rend l'échec de la dernière lecture. */
function usePolling(active: boolean, refresh: () => Promise<unknown>): unknown {
  const [error, setError] = useState<unknown>(null);
  useEffect(() => {
    if (!active) return;
    let current = true;
    const timer = setInterval(() => {
      refresh().then(
        () => {
          if (current) setError(null);
        },
        (failure: unknown) => {
          if (current) setError(failure);
        },
      );
    }, POLL_MS);
    return () => {
      current = false;
      clearInterval(timer);
    };
  }, [active, refresh]);
  return error;
}
