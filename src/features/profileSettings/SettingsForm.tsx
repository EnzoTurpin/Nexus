import { FormError } from "../../components/FormError";
import { t } from "../../i18n/translate";
import type { ProfileSettings } from "../../types/Ipc.types";
import { SettingsFormFields } from "./SettingsFormFields";
import { SETTINGS_SECTIONS } from "./settingsSections";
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

  return (
    <form
      className="profile-settings__section"
      onSubmit={form.submit}
      noValidate
      aria-labelledby={SETTINGS_SECTIONS.profile}
    >
      <h3 id={SETTINGS_SECTIONS.profile} className="profile-settings__heading" tabIndex={-1}>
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
