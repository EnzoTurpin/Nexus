import { useAppContext } from "../../app/AppContext";
import { t } from "../../i18n/translate";
import { ApiKeySettings } from "./ApiKeySettings";
import { AutostartSettings } from "./AutostartSettings";
import { BackupSettings } from "./BackupSettings";
import { useApiKeySettings } from "./useApiKeySettings";
import { useAutostart } from "./useAutostart";
import { useBackups } from "./useBackups";
import "./settings.css";

/** Paramètres communs à tous les profils, ouverts depuis le choix du profil. */
export function GeneralSettings() {
  const { dispatch } = useAppContext();
  const apiKey = useApiKeySettings();
  const autostart = useAutostart();
  const backups = useBackups();
  // Quitter l'écran cacherait la fin de l'enregistrement, réussie ou non.
  const busy = apiKey.busy || autostart.change.pending || backups.change.pending;

  return (
    <section className="settings" aria-labelledby="settings-title">
      <h2 id="settings-title" className="screen__title">
        {t("settings.general.title")}
      </h2>
      <p className="settings__intro">{t("settings.general.intro")}</p>
      <ApiKeySettings settings={apiKey} />
      <AutostartSettings autostart={autostart} />
      <BackupSettings backups={backups} />
      <button
        type="button"
        className="button button--quiet"
        aria-disabled={busy}
        onClick={() => {
          if (!busy) dispatch({ type: "generalSettingsClosed" });
        }}
      >
        {t("settings.general.back")}
      </button>
    </section>
  );
}
