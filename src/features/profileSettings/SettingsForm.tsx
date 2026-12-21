import { type SubmitEvent, useCallback, useEffect, useId, useRef, useState } from "react";

import { FormError } from "../../components/FormError";
import { PinField } from "../../components/PinField";
import { TextField } from "../../components/TextField";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { t } from "../../i18n/translate";
import { toIpcFailure } from "../../services/ipc/IpcFailure";
import { updateProfileSettings } from "../../services/profileService";
import type { ProfileSettings, ProfileSettingsInput } from "../../types/Ipc.types";
import { AutonomyFieldset, CapabilitiesFieldset } from "./SettingsFields";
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
  readonly onSaved: (settings: ProfileSettings) => void;
}

const PIN_ERRORS: readonly string[] = ["PIN_REJECTED", "PIN_LOCKED", "INVALID_PIN_FORMAT"];

/** Réglages du profil ouvert ; son PIN, s'il en a un, est redemandé à chaque enregistrement. */
export function SettingsForm({ settings, onSaved }: SettingsFormProps) {
  const [saved, setSaved] = useState(settings);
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
    if (action.error !== null && PIN_ERRORS.includes(toIpcFailure(action.error).code)) {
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
      <TextField
        label={t("profileSettings.form.nameLabel")}
        value={draft.displayName}
        onChange={(displayName) => {
          update({ displayName });
        }}
        error={errors.displayName}
        inputRef={nameInput}
      />
      <AutonomyFieldset
        value={draft.autonomy}
        onChange={(autonomy) => {
          update({ autonomy });
        }}
      />
      <CapabilitiesFieldset
        value={draft.capabilities}
        onChange={(capabilities) => {
          update({ capabilities });
        }}
      />
      <TextField
        label={t("profileSettings.budget.label")}
        value={draft.budget}
        onChange={(budget) => {
          update({ budget });
        }}
        hint={t("profileSettings.budget.hint")}
        error={errors.budget}
        inputRef={budgetInput}
      />
      {saved.hasPin ? (
        <PinField
          label={t("profileSettings.form.pinLabel")}
          value={draft.pin}
          onChange={(pin) => {
            update({ pin });
          }}
          error={errors.pin}
          inputRef={pinInput}
        />
      ) : null}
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
