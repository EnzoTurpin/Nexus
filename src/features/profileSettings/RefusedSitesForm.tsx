import { useId } from "react";

import { FormError } from "../../components/FormError";
import { PinField } from "../../components/PinField";
import { errorMessage } from "../../i18n/errorMessage";
import { t } from "../../i18n/translate";
import { useRefusedSitesForm } from "./useRefusedSitesForm";

interface RefusedSitesFormProps {
  readonly initial: readonly string[];
  readonly hasPin: boolean;
  readonly labelledBy: string;
}

interface SiteListProps {
  readonly text: string;
  readonly onChange: (text: string) => void;
  readonly pending: boolean;
  /** Refus de la liste elle-même ; nul sinon. */
  readonly error: unknown;
}

function SiteList({ text, onChange, pending, error }: SiteListProps) {
  const id = useId();
  return (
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
          onChange(event.target.value);
        }}
        autoComplete="off"
        spellCheck={false}
        // Pendant l'envoi, une saisie serait remplacée par la liste gardée.
        readOnly={pending}
        aria-invalid={error === null ? undefined : true}
        aria-describedby={error === null ? undefined : `${id}-error`}
      />
      {error === null ? null : (
        <p id={`${id}-error`} className="field__error" role="alert">
          {errorMessage(error)}
        </p>
      )}
    </div>
  );
}

/** Sites refusés par le profil ouvert ; son PIN est redemandé à chaque enregistrement. */
export function RefusedSitesForm({ initial, hasPin, labelledBy }: RefusedSitesFormProps) {
  const { text, change, done, invalid, pin, action, submit } = useRefusedSitesForm(initial, hasPin);
  return (
    <form
      className="pin-settings__fields"
      onSubmit={submit}
      noValidate
      aria-labelledby={labelledBy}
    >
      <SiteList
        text={text}
        onChange={change}
        pending={action.pending}
        error={invalid ? action.error : null}
      />
      {hasPin ? (
        <PinField
          label={t("profileSettings.sites.pinLabel")}
          value={pin.value}
          onChange={pin.change}
          error={pin.error}
          inputRef={pin.input}
        />
      ) : null}
      <FormError error={invalid ? null : action.error} />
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
