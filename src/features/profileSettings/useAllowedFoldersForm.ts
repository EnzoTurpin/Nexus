import { type SubmitEvent, useCallback, useEffect, useRef, useState } from "react";

import { useAsyncAction } from "../../hooks/useAsyncAction";
import { addFolder, removeFolder } from "../../services/folderService";
import type { AllowedFolder } from "../../types/Ipc.types";
import { ownPin } from "./pinDraft";
import { usePinEntry } from "./usePinEntry";

/** Issue du dernier changement, annoncée sous la liste. */
export type FolderChange = "added" | "removed" | "unchanged";

/** Dossiers autorisés : ajout par la fenêtre de Windows et retrait, PIN redemandé. */
export function useAllowedFoldersForm(initial: readonly AllowedFolder[], hasPin: boolean) {
  const [folders, setFolders] = useState(initial);
  const [change, setChange] = useState<FolderChange | null>(null);
  const addButton = useRef<HTMLButtonElement>(null);

  const send = useCallback(async (removed: number | null, pin: string | null) => {
    const updated = removed === null ? await addFolder(pin) : await removeFolder(removed, pin);
    if (updated === null) {
      setChange("unchanged");
      return;
    }
    setFolders(updated);
    setChange(removed === null ? "added" : "removed");
  }, []);
  const action = useAsyncAction(send);
  const pin = usePinEntry(hasPin, action.error);

  // Le bouton « Retirer » pressé a disparu avec sa ligne : le focus ne doit pas se perdre.
  useEffect(() => {
    if (change === "removed") addButton.current?.focus();
  }, [change]);

  const start = (removed: number | null) => {
    if (action.pending || pin.isMissing()) return;
    // Le PIN ne reste pas dans le formulaire une fois envoyé.
    pin.clear();
    setChange(null);
    action.run(removed, ownPin(pin.value, hasPin));
  };

  const submit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    start(null);
  };

  return { folders, change, addButton, pin, action, submit, remove: start };
}
