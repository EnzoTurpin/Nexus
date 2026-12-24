import { useId } from "react";

import { FormError } from "../../components/FormError";
import { t } from "../../i18n/translate";
import type { useAutostart } from "./useAutostart";

interface AutostartSettingsProps {
  /** Tenu par l'écran, qui ne se quitte pas pendant un enregistrement. */
  readonly autostart: ReturnType<typeof useAutostart>;
}

/**
 * Démarrage de NEXUS avec Windows. La case montre l'état réel de Windows : elle ne change
 * qu'après la réponse du cœur, et suit une désactivation faite dans le Gestionnaire des tâches.
 */
export function AutostartSettings({ autostart }: AutostartSettingsProps) {
  const { status, change } = autostart;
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
