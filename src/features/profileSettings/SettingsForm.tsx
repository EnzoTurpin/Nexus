import { type SubmitEvent, useCallback, useEffect, useId, useRef, useState } from "react";

import { FormError } from "../../components/FormError";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { t } from "../../i18n/translate";
import { updateProfileSettings } from "../../services/profileService";
import type { ProfileSettings, ProfileSettingsInput } from "../../types/Ipc.types";
import { SettingsFormFields } from "./SettingsFormFields";
import { isPinRefusal } from "./pinDraft";
import {
  type Draft,
  type DraftErrors,
  NO_ERRORS,
  draftErrors,
  draftFrom,
  draftInput,
} from "./settingsDraft";

interface SettingsFormProps {
  readonly settings: ProfileSettings;
  /** Tenu par l'état de l'application : la section du PIN peut le changer après la lecture. */
  readonly hasPin: boolean;
  readonly onSaved: (settings: ProfileSettings) => void;
}

/** Réglages du profil ouvert ; son PIN, s'il en a un, est redemandé à chaque enregistrement. */
export function SettingsForm({ settings, hasPin, onSaved }: SettingsFormProps) {
  const [stored, setSaved] = useState(settings);
  const saved = { ...stored, hasPin };
  const [draft, setDraft] = useState(() => draftFrom(settings));
  const [errors, setErrors] = useState<DraftErrors>(NO_ERRORS);
  const [done, setDone] = useState(false);
  const titleId = useId();
  const nameInput = useRef<HTMLInputElement>(null);
  const budgetInput = useRef<HTMLInputElement>(null);
  const pinInput = useRef<HTMLInputElement>(null);

  const save = useCallback(
    async (input: ProfileSettingsInput, pin: string | null) => {
      const updated = await updateProfileSettings(input, pin);
      // Le formulaire reprend ce que le cœur a enregistré (nom rogné, budget relu).
      setSaved(updated);
      setDraft(draftFrom(updated));
      setDone(true);
      onSaved(updated);
    },
    [onSaved],
  );
  const action = useAsyncAction(save);

  // Après un refus du PIN, le focus revient au champ vidé, pour le retaper sans chercher.
  useEffect(() => {
    if (isPinRefusal(action.error)) {
      pinInput.current?.focus();
    }
  }, [action.error]);

  const update = (patch: Partial<Draft>) => {
    setDone(false);
    setDraft((current) => ({ ...current, ...patch }));
    // Une erreur porte sur l'ancienne saisie : elle disparaît dès que le champ change.
    setErrors((current) => ({ ...current, ...clearedErrors(patch) }));
  };

  const submit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (action.pending) return;
    const found = draftErrors(draft, saved);
    setErrors(found);
    const input = draftInput(draft, saved);
    const invalid = (["displayName", "budget", "pin"] as const).find((key) => found[key] !== null);
    if (invalid !== undefined || input === null) {
      const field = { displayName: nameInput, budget: budgetInput, pin: pinInput };
      if (invalid !== undefined) field[invalid].current?.focus();
      return;
    }
    // Le PIN ne reste pas dans le formulaire une fois envoyé.
    setDraft((current) => ({ ...current, pin: "" }));
    action.run(input, saved.hasPin ? draft.pin : null);
  };

  return (
    <form
      className="profile-settings__section"
      onSubmit={submit}
      noValidate
      aria-labelledby={titleId}
    >
      <h3 id={titleId} className="profile-settings__heading">
        {t("profileSettings.form.title")}
      </h3>
      <SettingsFormFields
        draft={draft}
        errors={errors}
        hasPin={saved.hasPin}
        onChange={update}
        nameInput={nameInput}
        budgetInput={budgetInput}
        pinInput={pinInput}
      />
      <FormError error={action.error} />
      <p className="profile-settings__saved" role="status">
        {done ? t("profileSettings.form.saved") : ""}
      </p>
      <div className="form-actions">
        <button type="submit" className="button" aria-disabled={action.pending}>
          {t(action.pending ? "profileSettings.form.saving" : "profileSettings.form.save")}
        </button>
      </div>
    </form>
  );
}

function clearedErrors(patch: Partial<Draft>): Partial<DraftErrors> {
  const keys = (["displayName", "budget", "pin"] as const).filter((key) => key in patch);
  return Object.fromEntries(keys.map((key) => [key, null]));
}
