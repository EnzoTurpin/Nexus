import { NexusCore } from "../../components/core/NexusCore";
import { FormError } from "../../components/FormError";
import { PinField } from "../../components/PinField";
import { TextField } from "../../components/TextField";
import { t } from "../../i18n/translate";
import { useCreateProfile } from "./useCreateProfile";

interface CreateProfileFormProps {
  /** Premier profil : pas de retour possible vers une liste vide. */
  readonly first: boolean;
  readonly onCancel: () => void;
}

/** Création d'un profil, puis son déverrouillage avec le PIN qui vient d'être choisi. */
export function CreateProfileForm({ first, onCancel }: CreateProfileFormProps) {
  const { draft, errors, form, action, onSubmit, update } = useCreateProfile();

  return (
    <form ref={form} className="create-profile" onSubmit={onSubmit} noValidate>
      <NexusCore state="idle" className="core--backdrop" />
      <h2 className="screen__title">
        {t(first ? "profiles.create.firstTitle" : "profiles.create.title")}
      </h2>
      <TextField
        label={t("profiles.create.nameLabel")}
        value={draft.name}
        onChange={update("name")}
        error={errors.name}
      />
      <PinField
        label={t("profiles.create.pinLabel")}
        value={draft.pin}
        onChange={update("pin")}
        hint={t("profiles.create.pinHint")}
        error={errors.pin}
      />
      <PinField
        label={t("profiles.create.pinConfirmLabel")}
        value={draft.confirmation}
        onChange={update("confirmation")}
        error={errors.confirmation}
      />
      <FormError error={action.error} />
      <div className="form-actions">
        {first ? null : (
          <button type="button" className="button button--quiet" onClick={onCancel}>
            {t("profiles.create.cancel")}
          </button>
        )}
        <button type="submit" className="button" disabled={action.pending}>
          {t(action.pending ? "profiles.create.submitting" : "profiles.create.submit")}
        </button>
      </div>
    </form>
  );
}
