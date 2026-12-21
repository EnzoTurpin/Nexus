import { type SubmitEvent, useCallback, useEffect, useRef, useState } from "react";

import { useAppContext } from "../../app/AppContext";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { createProfile } from "../../services/profileService";
import {
  type Draft,
  type DraftErrors,
  NO_ERRORS,
  draftErrors,
  hasErrors,
} from "./createProfileDraft";
import { profileId } from "./profileId";
import { useUnlock } from "./useUnlock";

/** Brouillon de la création d'un profil, sa vérification, puis la création et l'ouverture. */
export function useCreateProfile() {
  const { state, dispatch } = useAppContext();
  const unlock = useUnlock();
  const [draft, setDraft] = useState<Draft>({ name: "", pin: "", confirmation: "" });
  const [errors, setErrors] = useState<DraftErrors>(NO_ERRORS);
  const form = useRef<HTMLFormElement>(null);
  // Profil déjà créé dont l'ouverture a échoué : un nouvel essai l'ouvre au lieu d'en créer un
  // second (`-2`).
  const created = useRef<string | null>(null);

  const create = useCallback(
    async (name: string, pin: string | null) => {
      if (created.current === null) {
        const taken = state.profiles.map((profile) => profile.id);
        const profile = await createProfile(profileId(name, taken), name, pin);
        created.current = profile.id;
        dispatch({ type: "profileCreated", profile });
      }
      await unlock(created.current, pin);
    },
    [state.profiles, dispatch, unlock],
  );
  const action = useAsyncAction(create);

  // Le focus va au premier champ en erreur, que l'erreur vienne du brouillon ou du cœur.
  useEffect(() => {
    form.current?.querySelector<HTMLElement>("[aria-invalid='true'], .form-error")?.focus();
  }, [errors]);

  const onSubmit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    const found = draftErrors(draft);
    setErrors(found);
    if (hasErrors(found)) return;
    setDraft({ name: draft.name, pin: "", confirmation: "" });
    action.run(draft.name.trim(), draft.pin === "" ? null : draft.pin);
  };

  const update = (field: keyof Draft) => (value: string) => {
    setDraft((current) => ({ ...current, [field]: value }));
  };

  return { draft, errors, form, action, onSubmit, update };
}
