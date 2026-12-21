import { type SubmitEvent, useCallback, useState } from "react";

import { useAppContext } from "../../app/AppContext";
import { FormError } from "../../components/FormError";
import { TextField } from "../../components/TextField";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { t } from "../../i18n/translate";
import { setApiKey } from "../../services/apiKeyService";
import { isApiKeyFormat } from "./apiKeyFormat";
import "./onboarding.css";

/**
 * Premier lancement : la clé d'API, commune aux profils, se saisit avant tout profil
 * (ADR-0014). « Plus tard » mène à la création du profil, qui s'ouvre sans clé.
 */
export function ApiKeySetup() {
  const { dispatch } = useAppContext();
  const [key, setKey] = useState("");
  const [formatError, setFormatError] = useState<string | null>(null);

  const save = useCallback(
    async (value: string) => {
      await setApiKey(value, null);
      dispatch({ type: "apiKeySaved" });
    },
    [dispatch],
  );
  const action = useAsyncAction(save);

  const onSubmit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!isApiKeyFormat(key)) {
      setFormatError(t("ipc.error.INVALID_API_KEY_FORMAT"));
      return;
    }
    setFormatError(null);
    // La clé ne reste pas dans l'interface une fois envoyée.
    const value = key.trim();
    setKey("");
    action.run(value);
  };

  return (
    <form className="onboarding" onSubmit={onSubmit} noValidate>
      <h2 className="screen__title">{t("onboarding.apiKey.title")}</h2>
      <p className="onboarding__intro">{t("onboarding.apiKey.intro")}</p>
      <TextField
        label={t("onboarding.apiKey.label")}
        type="password"
        value={key}
        onChange={setKey}
        hint={t("onboarding.apiKey.hint")}
        error={formatError}
      />
      <FormError error={action.error} />
      <div className="form-actions">
        <button
          type="button"
          className="button button--quiet"
          disabled={action.pending}
          onClick={() => {
            dispatch({ type: "apiKeySkipped" });
          }}
        >
          {t("onboarding.apiKey.later")}
        </button>
        <button type="submit" className="button" disabled={action.pending}>
          {t(action.pending ? "onboarding.apiKey.submitting" : "onboarding.apiKey.submit")}
        </button>
      </div>
      <p className="onboarding__note">{t("onboarding.apiKey.laterHint")}</p>
    </form>
  );
}
