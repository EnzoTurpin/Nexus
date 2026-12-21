import { type SubmitEvent, useCallback, useId, useRef, useState } from "react";

import { useAppContext } from "../../app/AppContext";
import { FormError } from "../../components/FormError";
import { TextField } from "../../components/TextField";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { t } from "../../i18n/translate";
import { deleteApiKey } from "../../services/apiKeyService";
import { useApiKeyEntry } from "../onboarding/useApiKeyEntry";
import { DeleteApiKey } from "./DeleteApiKey";

const NOTICES = {
  saved: "settings.apiKey.saved",
  deleted: "settings.apiKey.deleted",
} as const;

type Notice = keyof typeof NOTICES | null;

/**
 * Clé d'API commune aux profils : enregistrée, remplacée ou supprimée sans PIN (amendement de
 * l'ADR-0014). Le cœur ne la renvoie jamais : l'écran ne sait que si elle existe. Une seule
 * action à la fois, pour que l'état affiché suive le dernier changement du trousseau.
 */
export function ApiKeySettings() {
  const { configured, notice, setNotice, entry, removal, busy, input } = useApiKeySettings();
  const titleId = useId();
  const submit = (event: SubmitEvent<HTMLFormElement>) => {
    if (busy) {
      event.preventDefault();
      return;
    }
    setNotice(null);
    entry.submit(event);
  };

  const submitLabel = configured ? "settings.apiKey.replace" : "settings.apiKey.save";
  return (
    <section className="settings__section" aria-labelledby={titleId}>
      <h3 id={titleId} className="settings__heading">
        {t("settings.apiKey.title")}
      </h3>
      <p className="settings__state">
        {t(configured ? "settings.apiKey.configured" : "settings.apiKey.missing")}
      </p>
      <p className="settings__notice" role="status">
        {notice === null ? "" : t(NOTICES[notice])}
      </p>
      <form className="settings__form" onSubmit={submit} noValidate>
        <TextField
          label={t(configured ? "settings.apiKey.replaceLabel" : "settings.apiKey.label")}
          type="password"
          value={entry.key}
          onChange={(key) => {
            setNotice(null);
            entry.setKey(key);
          }}
          hint={t("settings.apiKey.hint")}
          error={entry.formatError}
          inputRef={input}
          autoComplete="new-password"
        />
        <FormError error={entry.action.error} />
        <div className="form-actions">
          <button type="submit" className="button" aria-disabled={busy}>
            {t(entry.action.pending ? "settings.apiKey.saving" : submitLabel)}
          </button>
        </div>
      </form>
      {configured ? <DeleteApiKey removal={removal} busy={busy} /> : null}
    </section>
  );
}

/** Enregistrement et suppression de la clé, la notice qui annonce le dernier, et leur état. */
function useApiKeySettings() {
  const { state, dispatch } = useAppContext();
  const [notice, setNotice] = useState<Notice>(null);
  const input = useRef<HTMLInputElement>(null);

  const saved = useCallback(() => {
    setNotice("saved");
    dispatch({ type: "apiKeySaved" });
  }, [dispatch]);
  const entry = useApiKeyEntry(saved);

  const remove = useCallback(async () => {
    await deleteApiKey();
    setNotice("deleted");
    dispatch({ type: "apiKeyDeleted" });
    // Le bouton de suppression disparaît avec la clé : le focus va au champ de la suivante.
    input.current?.focus();
  }, [dispatch]);
  const removal = useAsyncAction(remove);

  const busy = entry.action.pending || removal.pending;
  return { configured: state.apiKeyConfigured, notice, setNotice, entry, removal, busy, input };
}
