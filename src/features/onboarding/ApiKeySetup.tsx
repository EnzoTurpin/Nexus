import { useCallback } from "react";

import { useAppContext } from "../../app/AppContext";
import { NexusCore } from "../../components/core/NexusCore";
import { FormError } from "../../components/FormError";
import { TextField } from "../../components/TextField";
import { t } from "../../i18n/translate";
import { useApiKeyEntry } from "./useApiKeyEntry";
import "./onboarding.css";

/**
 * Premier lancement : la clé d'API, commune aux profils, se saisit avant tout profil
 * (ADR-0014). « Plus tard » mène à la création du profil, qui s'ouvre sans clé.
 */
export function ApiKeySetup() {
  const { dispatch } = useAppContext();
  const saved = useCallback(() => {
    dispatch({ type: "apiKeySaved" });
  }, [dispatch]);
  const entry = useApiKeyEntry(saved);

  return (
    <form className="onboarding" onSubmit={entry.submit} noValidate>
      <NexusCore state="idle" className="core--backdrop" />
      <h2 className="screen__title">{t("onboarding.apiKey.title")}</h2>
      <p className="onboarding__intro">{t("onboarding.apiKey.intro")}</p>
      <TextField
        label={t("onboarding.apiKey.label")}
        type="password"
        value={entry.key}
        onChange={entry.setKey}
        hint={t("onboarding.apiKey.hint")}
        error={entry.formatError}
        autoComplete="new-password"
      />
      <FormError error={entry.action.error} />
      <div className="form-actions">
        <button
          type="button"
          className="button button--quiet"
          disabled={entry.action.pending}
          onClick={() => {
            dispatch({ type: "apiKeySkipped" });
          }}
        >
          {t("onboarding.apiKey.later")}
        </button>
        <button type="submit" className="button" disabled={entry.action.pending}>
          {t(entry.action.pending ? "onboarding.apiKey.submitting" : "onboarding.apiKey.submit")}
        </button>
      </div>
      <p className="onboarding__note">{t("onboarding.apiKey.laterHint")}</p>
    </form>
  );
}
