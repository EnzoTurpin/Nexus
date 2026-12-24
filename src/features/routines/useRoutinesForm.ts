import { type SubmitEvent, useCallback, useEffect, useRef, useState } from "react";

import { useAsyncAction } from "../../hooks/useAsyncAction";
import { addRoutine, deleteRoutine, setRoutineActive } from "../../services/routineService";
import type { Routine, RoutineInput } from "../../types/Ipc.types";
import { ownPin } from "../profileSettings/pinDraft";
import { usePinEntry } from "../profileSettings/usePinEntry";
import { type DraftField, EMPTY_DRAFT, type RoutineDraft, validateDraft } from "./routineDraft";

/** Issue du dernier changement, annoncée sous la liste. */
export type RoutineChange = "added" | "changed" | "deleted";

type Work =
  | { readonly kind: "added"; readonly routine: RoutineInput; readonly pin: string | null }
  | { readonly kind: "changed"; readonly id: number; readonly active: boolean }
  | { readonly kind: "deleted"; readonly id: number };

function perform(work: Work): Promise<readonly Routine[]> {
  switch (work.kind) {
    case "added":
      return addRoutine(work.routine, work.pin);
    case "changed":
      return setRoutineActive(work.id, work.active);
    case "deleted":
      return deleteRoutine(work.id);
  }
}

/** Routines du profil : le PIN n'est demandé que pour en ajouter une, la seule à engager une dépense. */
export function useRoutinesForm(initial: readonly Routine[], hasPin: boolean) {
  const [routines, setRoutines] = useState(initial);
  const [draft, setDraft] = useState<RoutineDraft>(EMPTY_DRAFT);
  const [invalid, setInvalid] = useState<{ readonly field: DraftField } | null>(null);
  const [change, setChange] = useState<RoutineChange | null>(null);
  const form = useRef<HTMLFormElement>(null);
  const addButton = useRef<HTMLButtonElement>(null);

  const send = useCallback(async (work: Work) => {
    setChange(null);
    setRoutines(await perform(work));
    if (work.kind === "added") setDraft(EMPTY_DRAFT);
    setChange(work.kind);
  }, []);
  const action = useAsyncAction(send);
  const pin = usePinEntry(hasPin, action.error);

  // Le bouton « Supprimer » pressé a disparu avec sa ligne : le focus ne doit pas se perdre.
  useEffect(() => {
    if (change === "deleted") addButton.current?.focus();
  }, [change]);

  // Le champ refusé reçoit le focus une fois son erreur affichée.
  useEffect(() => {
    if (invalid !== null) form.current?.querySelector<HTMLElement>("[aria-invalid=true]")?.focus();
  }, [invalid]);

  const edit = (changes: Partial<RoutineDraft>) => {
    setDraft((current) => ({ ...current, ...changes }));
    setInvalid(null);
  };

  const submit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (action.pending) return;
    const checked = validateDraft(draft);
    if (!checked.valid) {
      // Un objet neuf à chaque essai : le focus revient au champ, même refusé deux fois.
      setInvalid({ field: checked.field });
      return;
    }
    if (pin.isMissing()) return;
    // Le PIN ne reste pas dans le formulaire une fois envoyé.
    pin.clear();
    action.run({ kind: "added", routine: checked.routine, pin: ownPin(pin.value, hasPin) });
  };

  return {
    routines,
    draft,
    edit,
    invalid: invalid?.field ?? null,
    change,
    form,
    addButton,
    pin,
    action,
    submit,
  };
}
