import { MainScreen } from "../features/main/MainScreen";
import { ApiKeySetup } from "../features/onboarding/ApiKeySetup";
import { ProfilesScreen } from "../features/profiles/ProfilesScreen";
import { GeneralSettings } from "../features/settings/GeneralSettings";
import { useAppVersion } from "../hooks/useAppVersion";
import { useFocusOnChange } from "../hooks/useFocusOnChange";
import { errorMessage } from "../i18n/errorMessage";
import { t } from "../i18n/translate";
import type { AsyncValue } from "../types/AsyncValue.types";
import { useAppContext } from "./AppContext";
import type { AppState } from "./appReducer";
import { GlobalBanners } from "./GlobalBanners";
import { useBoot } from "./useBoot";

function ScreenContent({ state, retry }: { state: AppState; retry: () => void }) {
  const { screen } = state;
  switch (screen.name) {
    case "boot":
      return <p role="status">{t("app.boot.loading")}</p>;
    case "bootFailed":
      return (
        <>
          <p role="alert">{t("app.boot.failed", { reason: errorMessage(screen.error) })}</p>
          <button type="button" className="button" onClick={retry}>
            {t("app.boot.retry")}
          </button>
        </>
      );
    case "apiKeySetup":
      return <ApiKeySetup />;
    case "profiles":
      return <ProfilesScreen />;
    case "generalSettings":
      return <GeneralSettings />;
    case "main":
      // Le réducteur n'ouvre `main` qu'avec un profil ; sinon, retour au choix du profil. La clé
      // remonte l'écran à chaque profil : rien de la conversation d'un autre ne peut y rester.
      return state.activeProfile === null ? (
        <ProfilesScreen />
      ) : (
        <MainScreen key={state.activeProfile.id} profile={state.activeProfile} />
      );
  }
}

function versionLabel(version: AsyncValue<string>): string {
  switch (version.status) {
    case "loading":
      return t("app.version.loading");
    case "ready":
      return t("app.version.ready", { version: version.value });
    case "error":
      return t("app.version.error");
  }
}

export function AppShell() {
  const { state, dispatch } = useAppContext();
  const retry = useBoot(dispatch);
  const version = useAppVersion();
  const screenRef = useFocusOnChange<HTMLDivElement>(state.screen.name);

  return (
    <div className="shell" data-screen={state.screen.name}>
      <GlobalBanners />
      <main className="shell__screen">
        {/* Le noyau porte déjà le nom à l'écran principal : le titre y reste pour les lecteurs d'écran. */}
        <h1 className={state.screen.name === "main" ? "visually-hidden" : "shell__title"}>
          {t("app.header.title")}
        </h1>
        <div ref={screenRef} className="shell__content" tabIndex={-1} data-focus-return>
          <ScreenContent state={state} retry={retry} />
        </div>
      </main>
      <footer className="shell__footer">{versionLabel(version)}</footer>
    </div>
  );
}
