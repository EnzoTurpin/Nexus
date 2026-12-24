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
  /** Clé d'API et restauration d'une sauvegarde, utiles avant même le premier profil. */
  readonly onSettings: () => void;
}

/** Création d'un profil, puis son déverrouillage avec le PIN qui vient d'être choisi. */
export function CreateProfileForm({ first, onCancel, onSettings }: CreateProfileFormProps) {
  const { draft, errors, form, action, created, onSubmit, update } = useCreateProfile();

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
        disabled={created !== null}
      />
      <PinFields created={created} draft={draft} errors={errors} update={update} />
      <FormError error={action.error} />
      <div className="form-actions">
        {first ? (
          <button
            type="button"
            className="button button--quiet"
            disabled={action.pending}
            onClick={onSettings}
          >
            {t("profiles.screen.settings")}
          </button>
        ) : (
          <button
            type="button"
            className="button button--quiet"
            disabled={action.pending}
            onClick={onCancel}
          >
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

type PinFieldsProps = Pick<
  ReturnType<typeof useCreateProfile>,
  "created" | "draft" | "errors" | "update"
>;

/** PIN choisi et confirmé ; une fois le profil créé, seulement retapé s'il en a un. */
function PinFields({ created, draft, errors, update }: PinFieldsProps) {
  if (created?.hasPin === false) return null;
  return (
    <>
      <PinField
        label={t("profiles.create.pinLabel")}
        value={draft.pin}
        onChange={update("pin")}
        hint={t("profiles.create.pinHint")}
        error={errors.pin}
      />
      {created === null ? (
        <PinField
          label={t("profiles.create.pinConfirmLabel")}
          value={draft.confirmation}
          onChange={update("confirmation")}
          error={errors.confirmation}
        />
      ) : null}
    </>
  );
}
