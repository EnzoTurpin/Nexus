import { type SubmitEvent, useCallback, useState } from "react";

import { type AsyncAction, useAsyncAction } from "../../hooks/useAsyncAction";
import { t } from "../../i18n/translate";
import { setApiKey } from "../../services/apiKeyService";
import { isApiKeyFormat } from "./apiKeyFormat";

export interface ApiKeyEntry {
  readonly key: string;
  /** Remplace la saisie et efface l'erreur de format, qui portait sur l'ancienne. */
  readonly setKey: (key: string) => void;
  /** Clé manifestement fausse, refusée sans appeler le cœur. */
  readonly formatError: string | null;
  readonly action: AsyncAction<[string]>;
  readonly submit: (event: SubmitEvent<HTMLFormElement>) => void;
}

/**
 * Saisie de la clé d'API, au premier lancement comme dans les paramètres : format vérifié, puis
 * envoi au cœur. Le champ se vide dès l'envoi : la clé ne reste pas dans l'interface.
 */
export function useApiKeyEntry(onSaved: () => void): ApiKeyEntry {
  const [key, setKey] = useState("");
  const [formatError, setFormatError] = useState<string | null>(null);

  const save = useCallback(
    async (value: string) => {
      await setApiKey(value);
      onSaved();
    },
    [onSaved],
  );
  const action = useAsyncAction(save);

  const submit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!isApiKeyFormat(key)) {
      setFormatError(t("ipc.error.INVALID_API_KEY_FORMAT"));
      return;
    }
    setFormatError(null);
    const value = key.trim();
    setKey("");
    action.run(value);
  };

  const type = (value: string) => {
    setFormatError(null);
    setKey(value);
  };

  return { key, setKey: type, formatError, action, submit };
}
