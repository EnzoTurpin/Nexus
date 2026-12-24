import { useEffect, useRef } from "react";

import { useAppContext } from "../app/AppContext";

/** Vrai quand NEXUS a ramené à la conversation : les réglages attendent, cachés. */
export function useSettingsSetAside(): boolean {
  const { state } = useAppContext();
  return state.screen.name === "main" && state.screen.settingsSetAside === true;
}

/**
 * Appelle `wipe` quand les réglages sont mis de côté : un code PIN tapé ne doit pas y attendre la
 * prochaine personne devant l'écran.
 */
export function useWipeWhenSetAside(wipe: () => void): void {
  const setAside = useSettingsSetAside();
  const latest = useRef(wipe);
  useEffect(() => {
    latest.current = wipe;
  });
  useEffect(() => {
    if (setAside) latest.current();
  }, [setAside]);
}
