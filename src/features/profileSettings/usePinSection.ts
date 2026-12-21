import { useCallback, useRef, useState } from "react";

import { useAppContext } from "../../app/AppContext";
import { t } from "../../i18n/translate";
import type { ProfileSummary } from "../../types/Ipc.types";
import type { ExclusiveRun } from "./pinDraft";

/** État partagé de la section du PIN : notice annoncée, envoi exclusif, suites d'un succès. */
export function usePinSection() {
  const { dispatch } = useAppContext();
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const heading = useRef<HTMLHeadingElement>(null);

  // La notice précédente s'efface à chaque envoi : la suivante, même identique, est annoncée.
  const exclusive = useCallback<ExclusiveRun>(async (task) => {
    setNotice("");
    setBusy(true);
    try {
      await task();
    } finally {
      setBusy(false);
    }
  }, []);

  // Après un retrait, le formulaire qui avait le focus disparaît : il revient au titre.
  const done = useCallback((message: string, focusTitle: boolean) => {
    setNotice(message);
    if (focusTitle) heading.current?.focus();
  }, []);

  const changed = useCallback(() => {
    dispatch({ type: "activePinChanged", hasPin: true });
    done(t("pinSettings.change.done"), false);
  }, [dispatch, done]);
  const removed = useCallback(() => {
    dispatch({ type: "activePinChanged", hasPin: false });
    done(t("pinSettings.remove.done"), true);
  }, [dispatch, done]);
  const reset = useCallback(
    (target: ProfileSummary) => {
      dispatch({ type: "profilePinReset", id: target.id });
      done(t("pinSettings.reset.done", { name: target.displayName }), true);
    },
    [dispatch, done],
  );

  return { notice, heading, shared: { busy, exclusive }, changed, removed, reset };
}
