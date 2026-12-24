import { useCallback, useRef, useState } from "react";

import { useAppContext } from "../../app/AppContext";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { deleteApiKey } from "../../services/apiKeyService";
import { useApiKeyEntry } from "../onboarding/useApiKeyEntry";

/** Dernier changement réussi de la clé, annoncé sous son état. */
export type ApiKeyNotice = "saved" | "deleted" | null;

/** Enregistrement et suppression de la clé, la notice qui annonce le dernier, et leur état. */
export function useApiKeySettings() {
  const { state, dispatch } = useAppContext();
  const [notice, setNotice] = useState<ApiKeyNotice>(null);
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
