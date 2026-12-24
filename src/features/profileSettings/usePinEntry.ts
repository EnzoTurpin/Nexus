import { useEffect, useRef, useState } from "react";

import { useWipeWhenSetAside } from "../../hooks/useSettingsSetAside";
import { t } from "../../i18n/translate";
import { isPinRefusal } from "./pinDraft";
import { useUnknownPin } from "./useUnknownPin";

/** Saisie du PIN d'un formulaire : vidée à l'envoi, reprise au clavier après un refus. */
export function usePinEntry(hasPin: boolean, failure: unknown) {
  const [value, setValue] = useState("");
  const [error, setError] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);

  useUnknownPin(failure, () => {
    input.current?.focus();
  });
  // Après un refus du PIN, le focus revient au champ vidé.
  useEffect(() => {
    if (isPinRefusal(failure)) input.current?.focus();
  }, [failure]);

  const change = (next: string) => {
    setValue(next);
    setError(null);
  };

  /** Vrai si le PIN manque ; le champ le signale et reçoit le focus. */
  const isMissing = (): boolean => {
    if (!hasPin || value !== "") return false;
    setError(t("profileSettings.form.pinError"));
    input.current?.focus();
    return true;
  };

  const clear = () => {
    setValue("");
  };
  useWipeWhenSetAside(clear);

  return { value, error, input, change, isMissing, clear };
}
