import { useCallback, useEffect, useId, useState } from "react";

import { FormError } from "../../components/FormError";
import { trackAsync } from "../../hooks/trackAsync";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { t } from "../../i18n/translate";
import { fetchAutostartStatus, setAutostart } from "../../services/autostartService";
import type { AsyncValue } from "../../types/AsyncValue.types";
import type { AutostartStatus } from "../../types/Ipc.types";

/**
 * Démarrage de NEXUS avec Windows. La case montre l'état réel de Windows : elle ne change
 * qu'après la réponse du cœur, et suit une désactivation faite dans le Gestionnaire des tâches.
 */
export function AutostartSettings() {
  const { status, change } = useAutostart();
  const titleId = useId();
  const hintId = useId();
  const value = status.status === "ready" ? status.value : null;
  const unavailable = value !== null && !value.available;

  return (
    <section className="settings__section" aria-labelledby={titleId}>
      <h3 id={titleId} className="settings__heading">
        {t("settings.autostart.title")}
      </h3>
      <label className="settings__toggle">
        <input
          type="checkbox"
          checked={value?.enabled ?? false}
          disabled={value === null || unavailable}
          aria-describedby={hintId}
          aria-busy={change.pending}
          onChange={(event) => {
            change.run(event.target.checked);
          }}
        />
        {t("settings.autostart.label")}
      </label>
      <p id={hintId} className="settings__state">
        {t(unavailable ? "settings.autostart.unavailable" : "settings.autostart.hint")}
      </p>
      <FormError error={status.status === "error" ? status.error : change.error} />
    </section>
  );
}

/** État lu à l'ouverture de l'écran, puis remplacé par celui que rend chaque changement. */
function useAutostart() {
  const [status, setStatus] = useState<AsyncValue<AutostartStatus>>({ status: "loading" });
  useEffect(() => trackAsync(fetchAutostartStatus, setStatus), []);

  const save = useCallback(async (enabled: boolean) => {
    try {
      setStatus({ status: "ready", value: await setAutostart(enabled) });
    } catch (error) {
      // Windows a pu changer malgré l'échec : la case montre l'état relu, avec l'erreur.
      trackAsync(fetchAutostartStatus, setStatus);
      throw error;
    }
  }, []);
  return { status, change: useAsyncAction(save) };
}
