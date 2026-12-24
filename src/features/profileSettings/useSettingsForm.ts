import {
  type Dispatch,
  type RefObject,
  type SetStateAction,
  type SubmitEvent,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";

import { useAsyncAction } from "../../hooks/useAsyncAction";
import { useWipeWhenSetAside } from "../../hooks/useSettingsSetAside";
import { updateProfileSettings } from "../../services/profileService";
import type { ProfileSettings, ProfileSettingsInput } from "../../types/Ipc.types";
import { isPinRefusal } from "./pinDraft";
import {
  type Draft,
  type DraftErrors,
  NO_ERRORS,
  draftErrors,
  draftFrom,
  draftInput,
} from "./settingsDraft";
import { useUnknownPin } from "./useUnknownPin";

const FIELDS = ["displayName", "budget", "pin"] as const;

/**
 * Brouillon des réglages, sa vérification et son envoi. `hasPin` vient de l'état de
 * l'application : la section du PIN peut le changer après la lecture des réglages.
 */
export function useSettingsForm(
  settings: ProfileSettings,
  hasPin: boolean,
  onSaved: (settings: ProfileSettings) => void,
) {
  const [draft, setDraft] = useState(() => draftFrom(settings));
  const [errors, setErrors] = useState<DraftErrors>(NO_ERRORS);
  // Trois refs distinctes : la règle react-hooks/refs refuse un objet de refs lu au rendu.
  const nameInput = useRef<HTMLInputElement>(null);
  const budgetInput = useRef<HTMLInputElement>(null);
  const pinInput = useRef<HTMLInputElement>(null);
  const { stored, done, setDone, action } = useSettingsSave(settings, onSaved, setDraft, pinInput);
  const saved = { ...stored, hasPin };

  const update = (patch: Partial<Draft>) => {
    setDone(false);
    setDraft((current) => ({ ...current, ...patch }));
    // Une erreur porte sur l'ancienne saisie : elle disparaît dès que le champ change.
    setErrors((current) => ({ ...current, ...clearedErrors(patch) }));
  };

  useWipeWhenSetAside(() => {
    setDraft((current) => ({ ...current, pin: "" }));
  });

  const submit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (action.pending) return;
    const found = draftErrors(draft, saved);
    setErrors(found);
    const input = draftInput(draft, saved);
    const invalid = FIELDS.find((key) => found[key] !== null);
    const field = { displayName: nameInput, budget: budgetInput, pin: pinInput };
    if (invalid !== undefined) field[invalid].current?.focus();
    if (invalid !== undefined || input === null) return;
    // Le PIN ne reste pas dans le formulaire une fois envoyé.
    setDraft((current) => ({ ...current, pin: "" }));
    action.run(input, saved.hasPin ? draft.pin : null);
  };

  return {
    hasPin: saved.hasPin,
    draft,
    errors,
    done,
    action,
    nameInput,
    budgetInput,
    pinInput,
    update,
    submit,
  };
}

/**
 * Envoi des réglages : le formulaire reprend ce que le cœur a enregistré (nom rogné, budget
 * relu) ; après un refus du PIN, le focus revient au champ vidé, pour le retaper sans chercher.
 */
function useSettingsSave(
  settings: ProfileSettings,
  onSaved: (settings: ProfileSettings) => void,
  setDraft: Dispatch<SetStateAction<Draft>>,
  pinInput: RefObject<HTMLInputElement | null>,
) {
  const [stored, setStored] = useState(settings);
  const [done, setDone] = useState(false);
  const save = useCallback(
    async (input: ProfileSettingsInput, pin: string | null) => {
      const updated = await updateProfileSettings(input, pin);
      setStored(updated);
      setDraft(draftFrom(updated));
      setDone(true);
      onSaved(updated);
    },
    [onSaved, setDraft],
  );
  const action = useAsyncAction(save);
  useUnknownPin(action.error, () => {
    pinInput.current?.focus();
  });
  useEffect(() => {
    if (isPinRefusal(action.error)) pinInput.current?.focus();
  }, [action.error, pinInput]);
  return { stored, done, setDone, action };
}

function clearedErrors(patch: Partial<Draft>): Partial<DraftErrors> {
  const keys = FIELDS.filter((key) => key in patch);
  return Object.fromEntries(keys.map((key) => [key, null]));
}
