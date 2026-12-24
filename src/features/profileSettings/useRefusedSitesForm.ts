import { type SubmitEvent, useCallback, useState } from "react";

import { useAsyncAction } from "../../hooks/useAsyncAction";
import { toIpcFailure } from "../../services/ipc/IpcFailure";
import { setRefusedSites } from "../../services/siteService";
import { ownPin } from "./pinDraft";
import { usePinEntry } from "./usePinEntry";

function sitesOf(text: string): readonly string[] {
  return text
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "");
}

/** Liste des sites refusés, un par ligne, et son envoi ; le PIN est redemandé si le profil en a un. */
export function useRefusedSitesForm(initial: readonly string[], hasPin: boolean) {
  const [text, setText] = useState(() => initial.join("\n"));
  const [done, setDone] = useState(false);

  const save = useCallback(async (sites: readonly string[], pin: string | null) => {
    // La liste gardée revient sans doublon ni adresse complète.
    setText((await setRefusedSites(sites, pin)).join("\n"));
    setDone(true);
  }, []);
  const action = useAsyncAction(save);
  const pin = usePinEntry(hasPin, action.error);

  const change = (next: string) => {
    setDone(false);
    setText(next);
  };

  const submit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (action.pending || pin.isMissing()) return;
    // Le PIN ne reste pas dans le formulaire une fois envoyé.
    pin.clear();
    setDone(false);
    action.run(sitesOf(text), ownPin(pin.value, hasPin));
  };

  const invalid = action.error !== null && toIpcFailure(action.error).code === "INVALID_SITE";

  return { text, change, done, invalid, pin, action, submit };
}
