import { useId } from "react";

import { FormError } from "../../components/FormError";
import { PinField } from "../../components/PinField";
import { t } from "../../i18n/translate";
import { useRefusedSitesForm } from "./useRefusedSitesForm";

interface RefusedSitesFormProps {
  readonly initial: readonly string[];
  readonly hasPin: boolean;
  readonly labelledBy: string;
}

/** Sites refusés par le profil ouvert ; son PIN est redemandé à chaque enregistrement. */
export function RefusedSitesForm({ initial, hasPin, labelledBy }: RefusedSitesFormProps) {
  const { text, change, done, pin, action, submit } = useRefusedSitesForm(initial, hasPin);
  const id = useId();
  return (
    <form
      className="pin-settings__fields"
      onSubmit={submit}
      noValidate
      aria-labelledby={labelledBy}
    >
      <div className="field">
        <label className="field__label" htmlFor={id}>
          {t("profileSettings.sites.label")}
        </label>
        <textarea
          id={id}
          className="field__input"
          rows={4}
          value={text}
          onChange={(event) => {
            change(event.target.value);
          }}
          autoComplete="off"
          spellCheck={false}
        />
      </div>
      {hasPin ? (
        <PinField
          label={t("profileSettings.sites.pinLabel")}
          value={pin.value}
          onChange={pin.change}
          error={pin.error}
          inputRef={pin.input}
        />
      ) : null}
      <FormError error={action.error} />
      <p className="profile-settings__saved" role="status">
        {done ? t("profileSettings.sites.saved") : ""}
      </p>
      <div className="form-actions">
        <button type="submit" className="button" aria-disabled={action.pending}>
          {t(action.pending ? "profileSettings.form.saving" : "profileSettings.sites.save")}
        </button>
      </div>
    </form>
  );
}
