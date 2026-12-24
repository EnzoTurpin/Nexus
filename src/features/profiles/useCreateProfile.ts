import { type SubmitEvent, useCallback, useEffect, useRef, useState } from "react";

import { useAppContext } from "../../app/AppContext";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { t } from "../../i18n/translate";
import { createProfile } from "../../services/profileService";
import type { ProfileSummary } from "../../types/Ipc.types";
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
  const [created, setCreated] = useState<ProfileSummary | null>(null);

  const create = useCallback(
    async (name: string, pin: string | null) => {
      let profile = created;
      if (profile === null) {
        const taken = state.profiles.map((other) => other.id);
        profile = await createProfile(profileId(name, taken), name, pin);
        setCreated(profile);
        dispatch({ type: "profileCreated", profile });
      }
      await unlock(profile.id, pin);
    },
    [created, state.profiles, dispatch, unlock],
  );
  const action = useAsyncAction(create);

  // Le focus va au premier champ en erreur, que l'erreur vienne du brouillon ou du cœur.
  useEffect(() => {
    form.current?.querySelector<HTMLElement>("[aria-invalid='true'], .form-error")?.focus();
  }, [errors]);

  const onSubmit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    const found = created === null ? draftErrors(draft) : retryErrors(draft, created);
    setErrors(found);
    if (hasErrors(found)) return;
    setDraft({ name: draft.name, pin: "", confirmation: "" });
    action.run(draft.name.trim(), draft.pin === "" ? null : draft.pin);
  };

  const update = (field: keyof Draft) => (value: string) => {
    setDraft((current) => ({ ...current, [field]: value }));
  };

  return { draft, errors, form, action, created, onSubmit, update };
}

/** Le profil existe déjà : seul son PIN, vidé à l'envoi, est à retaper. */
function retryErrors(draft: Draft, { hasPin }: ProfileSummary): DraftErrors {
  const missing = hasPin && draft.pin === "";
  return { ...NO_ERRORS, pin: missing ? t("profileSettings.form.pinError") : null };
}
