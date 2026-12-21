import { type SubmitEvent, useCallback, useEffect, useRef, useState } from "react";

import { useAppContext } from "../../app/AppContext";
import { FormError } from "../../components/FormError";
import { PinField } from "../../components/PinField";
import { TextField } from "../../components/TextField";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { t } from "../../i18n/translate";
import { createProfile } from "../../services/profileService";
import { isPinFormat } from "./pinFormat";
import { profileId } from "./profileId";
import { useUnlock } from "./useUnlock";

/** Longueur du nom affiché côté cœur (`crates/nexus-core/src/profile.rs`). */
const MAX_NAME_CHARS = 40;

interface Draft {
  readonly name: string;
  readonly pin: string;
  readonly confirmation: string;
}

interface DraftErrors {
  readonly name: string | null;
  readonly pin: string | null;
  readonly confirmation: string | null;
}

const NO_ERRORS: DraftErrors = { name: null, pin: null, confirmation: null };

/** Vérifie le brouillon avant l'envoi ; le cœur reste l'arbitre. */
export function draftErrors({ name, pin, confirmation }: Draft): DraftErrors {
  const length = Array.from(name.trim()).length;
  return {
    name: length === 0 || length > MAX_NAME_CHARS ? t("profiles.create.nameError") : null,
    pin: pin === "" || isPinFormat(pin) ? null : t("ipc.error.INVALID_PIN_FORMAT"),
    confirmation: pin === confirmation ? null : t("profiles.create.pinMismatch"),
  };
}

function hasErrors(errors: DraftErrors): boolean {
  return Object.values(errors).some((error) => error !== null);
}

interface CreateProfileFormProps {
  /** Premier profil : pas de retour possible vers une liste vide. */
  readonly first: boolean;
  readonly onCancel: () => void;
}

/** Création d'un profil, puis son déverrouillage avec le PIN qui vient d'être choisi. */
export function CreateProfileForm({ first, onCancel }: CreateProfileFormProps) {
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

  return (
    <form ref={form} className="create-profile" onSubmit={onSubmit} noValidate>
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
