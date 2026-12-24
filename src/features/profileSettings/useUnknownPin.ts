import { useEffect, useRef } from "react";

import { useAppContext } from "../../app/AppContext";
import { isPinExpected } from "./pinDraft";

/**
 * Le cœur refuse le PIN d'un profil que l'interface croit sans code : le champ apparaît, au lieu de
 * laisser chaque essai compter comme un échec. `focusPin` est appelé une fois que le champ existe.
 */
export function useUnknownPin(failure: unknown, focusPin: () => void): void {
  const { state, dispatch } = useAppContext();
  const believedAbsent = state.activeProfile?.hasPin === false;
  // Un formulaire garde son dernier échec : relu après un retrait du PIN, il le ferait réapparaître.
  const seen = useRef<unknown>(null);
  const revealing = useRef(false);
  const focus = useRef(focusPin);
  useEffect(() => {
    focus.current = focusPin;
  });

  useEffect(() => {
    if (failure === seen.current) return;
    seen.current = failure;
    if (!believedAbsent || !isPinExpected(failure)) return;
    revealing.current = true;
    dispatch({ type: "activePinChanged", hasPin: true });
  }, [believedAbsent, failure, dispatch]);

  useEffect(() => {
    if (believedAbsent || !revealing.current) return;
    revealing.current = false;
    focus.current();
  }, [believedAbsent]);
}
