import { type SubmitEvent, useCallback, useState } from "react";

import { useAsyncAction } from "../../hooks/useAsyncAction";
import { setAllowedApplications } from "../../services/applicationService";
import { toIpcFailure } from "../../services/ipc/IpcFailure";
import type { Application } from "../../types/Ipc.types";
import { MAX_ALLOWED_APPS, sortApps } from "./appSearch";
import { ownPin } from "./pinDraft";
import { usePinEntry } from "./usePinEntry";

function allowedIds(apps: readonly Application[]): ReadonlySet<string> {
  return new Set(apps.filter((app) => app.allowed).map((app) => app.id));
}

/** Choix des applications autorisées et leur envoi, PIN redemandé si le profil en a un. */
export function useAllowedAppsForm(initial: readonly Application[], hasPin: boolean) {
  const [apps, setApps] = useState(() => sortApps(initial));
  const [selected, setSelected] = useState(() => allowedIds(initial));
  const [done, setDone] = useState(false);

  const save = useCallback(async (ids: readonly string[], pin: string | null) => {
    const updated = await setAllowedApplications(ids, pin);
    setApps(sortApps(updated));
    setSelected(allowedIds(updated));
    setDone(true);
  }, []);
  const action = useAsyncAction(save);
  const pin = usePinEntry(hasPin, action.error);
  const tooMany = selected.size > MAX_ALLOWED_APPS;
  const outdated =
    action.error !== null && toIpcFailure(action.error).code === "UNKNOWN_APPLICATION";

  const toggle = (id: string, checked: boolean) => {
    // Pendant l'envoi, un choix serait remplacé par la liste relue : il est ignoré.
    if (action.pending) return;
    setDone(false);
    const next = new Set(selected);
    if (checked) next.add(id);
    else next.delete(id);
    setSelected(next);
  };

  const submit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (action.pending || tooMany || pin.isMissing()) return;
    // Le PIN ne reste pas dans le formulaire une fois envoyé.
    pin.clear();
    setDone(false);
    action.run([...selected], ownPin(pin.value, hasPin));
  };

  return { apps, selected, toggle, pin, done, tooMany, outdated, action, submit };
}
