import { useId } from "react";

import { FormError } from "../../components/FormError";
import { t } from "../../i18n/translate";
import type { ProfileSettings } from "../../types/Ipc.types";
import { SettingsFormFields } from "./SettingsFormFields";
import { useSettingsForm } from "./useSettingsForm";

interface SettingsFormProps {
  readonly settings: ProfileSettings;
  /** Tenu par l'état de l'application : la section du PIN peut le changer après la lecture. */
  readonly hasPin: boolean;
  readonly onSaved: (settings: ProfileSettings) => void;
}

/** Réglages du profil ouvert ; son PIN, s'il en a un, est redemandé à chaque enregistrement. */
export function SettingsForm({ settings, hasPin, onSaved }: SettingsFormProps) {
  const form = useSettingsForm(settings, hasPin, onSaved);
  const titleId = useId();

  return (
    <form
      className="profile-settings__section"
      onSubmit={form.submit}
      noValidate
      aria-labelledby={titleId}
    >
      <h3 id={titleId} className="profile-settings__heading">
        {t("profileSettings.form.title")}
      </h3>
      <SettingsFormFields
        draft={form.draft}
        errors={form.errors}
        hasPin={form.hasPin}
        onChange={form.update}
        nameInput={form.nameInput}
        budgetInput={form.budgetInput}
        pinInput={form.pinInput}
      />
      <FormError error={form.action.error} />
      <p className="profile-settings__saved" role="status">
        {form.done ? t("profileSettings.form.saved") : ""}
      </p>
      <div className="form-actions">
        <button type="submit" className="button" aria-disabled={form.action.pending}>
          {t(form.action.pending ? "profileSettings.form.saving" : "profileSettings.form.save")}
        </button>
      </div>
    </form>
  );
}
