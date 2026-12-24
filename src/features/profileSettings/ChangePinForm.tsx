import { type SubmitEvent, useId, useState } from "react";

import { useWipeWhenSetAside } from "../../hooks/useSettingsSetAside";
import { t } from "../../i18n/translate";
import { setPin } from "../../services/profileService";
import { PinFormFooter } from "./PinFormFooter";
import { ChangePinFields } from "./ChangePinFields";
import {
  EMPTY_PIN_DRAFT,
  type ExclusiveRun,
  NO_PIN_ERRORS,
  type PinDraft,
  type PinDraftErrors,
  hasPinErrors,
  ownPin,
  pinDraftErrors,
} from "./pinDraft";
import { usePinForm } from "./usePinForm";

interface ChangePinFormProps {
  readonly hasPin: boolean;
  /** Un envoi du PIN est en cours dans la section. */
  readonly busy: boolean;
  readonly exclusive: ExclusiveRun;
  readonly onChanged: () => void;
}

/**
 * Pose un PIN, ou le remplace : l'actuel est alors redemandé, le nouveau saisi deux fois. Après
 * un succès, le focus reste sur le bouton ; la région d'état annonce l'enregistrement.
 */
export function ChangePinForm({ hasPin, busy, exclusive, onChanged }: ChangePinFormProps) {
  const [draft, setDraft] = useState<PinDraft>(EMPTY_PIN_DRAFT);
  const [errors, setErrors] = useState<PinDraftErrors>(NO_PIN_ERRORS);
  const titleId = useId();
  const { form, action, tried } = usePinForm(exclusive, setPin, onChanged);
  useWipeWhenSetAside(() => {
    setDraft(EMPTY_PIN_DRAFT);
  });

  const submit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (busy) return;
    const found = pinDraftErrors(draft, hasPin);
    setErrors(found);
    tried();
    if (hasPinErrors(found)) return;
    // Aucun PIN ne reste dans le formulaire une fois envoyé, même refusé.
    setDraft(EMPTY_PIN_DRAFT);
    action.run(ownPin(draft.current, hasPin), draft.next);
  };

  return (
    <form
      ref={form}
      className="pin-settings__form"
      onSubmit={submit}
      noValidate
      aria-labelledby={titleId}
    >
      <h4 id={titleId} className="pin-settings__subheading">
        {t(hasPin ? "pinSettings.change.titleChange" : "pinSettings.change.titleSet")}
      </h4>
      <ChangePinFields
        hasPin={hasPin}
        draft={draft}
        errors={errors}
        onChange={(field, value) => {
          setDraft((current) => ({ ...current, [field]: value }));
          setErrors((current) => ({ ...current, [field]: null }));
        }}
      />
      <PinFormFooter
        error={action.error}
        busy={busy}
        label={t(submitKey(hasPin, action.pending))}
      />
    </form>
  );
}

function submitKey(hasPin: boolean, pending: boolean) {
  if (pending) return "pinSettings.change.submitting";
  return hasPin ? "pinSettings.change.submitChange" : "pinSettings.change.submitSet";
}
