import { useAppContext } from "../../app/AppContext";
import { t } from "../../i18n/translate";
import { ApiKeySettings } from "./ApiKeySettings";
import { AutostartSettings } from "./AutostartSettings";
import "./settings.css";

/** Paramètres communs à tous les profils, ouverts depuis le choix du profil. */
export function GeneralSettings() {
  const { dispatch } = useAppContext();

  return (
    <section className="settings" aria-labelledby="settings-title">
      <h2 id="settings-title" className="screen__title">
        {t("settings.general.title")}
      </h2>
      <p className="settings__intro">{t("settings.general.intro")}</p>
      <ApiKeySettings />
      <AutostartSettings />
      <button
        type="button"
        className="button button--quiet"
        onClick={() => {
          dispatch({ type: "generalSettingsClosed" });
        }}
      >
        {t("settings.general.back")}
      </button>
    </section>
  );
}
