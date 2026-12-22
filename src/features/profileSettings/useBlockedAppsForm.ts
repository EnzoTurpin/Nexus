import { type SubmitEvent, useCallback, useState } from "react";

import { useAsyncAction } from "../../hooks/useAsyncAction";
import { setBlockedApplications } from "../../services/applicationService";
import { toIpcFailure } from "../../services/ipc/IpcFailure";
import type { Application } from "../../types/Ipc.types";
import { sortApps } from "./appSearch";
import { ownPin } from "./pinDraft";
import { usePinEntry } from "./usePinEntry";

function blockedIds(apps: readonly Application[]): ReadonlySet<string> {
  return new Set(apps.filter((app) => app.blocked).map((app) => app.id));
}

/** Choix des applications bloquées et leur envoi, PIN redemandé si le profil en a un. */
export function useBlockedAppsForm(initial: readonly Application[], hasPin: boolean) {
  const [apps, setApps] = useState(() => sortApps(initial));
  const [selected, setSelected] = useState(() => blockedIds(initial));
  const [done, setDone] = useState(false);

  const save = useCallback(async (ids: readonly string[], pin: string | null) => {
    const updated = await setBlockedApplications(ids, pin);
    setApps(sortApps(updated));
    setSelected(blockedIds(updated));
    setDone(true);
  }, []);
  const action = useAsyncAction(save);
  const pin = usePinEntry(hasPin, action.error);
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
    if (action.pending || pin.isMissing()) return;
    // Le PIN ne reste pas dans le formulaire une fois envoyé.
    pin.clear();
    setDone(false);
    action.run([...selected], ownPin(pin.value, hasPin));
  };

  return { apps, selected, toggle, pin, done, outdated, action, submit };
}
