import { useAppVersion } from "../hooks/useAppVersion";
import { useFocusOnChange } from "../hooks/useFocusOnChange";
import { errorMessage } from "../i18n/errorMessage";
import { t } from "../i18n/translate";
import type { AsyncValue } from "../types/AsyncValue.types";
import { useAppContext } from "./AppContext";
import type { AppState } from "./appReducer";
import { GlobalBanners } from "./GlobalBanners";
import { useBoot } from "./useBoot";

// Les écrans définitifs arrivent avec les livraisons 5b à 5f ; ceux-ci posent l'aiguillage.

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
      return <h2 className="screen__title">{t("app.screen.apiKeySetup")}</h2>;
    case "profiles":
      return <h2 className="screen__title">{t("app.screen.profiles")}</h2>;
    case "main":
      return (
        <h2 className="screen__title">
          {t("app.screen.main", { name: state.activeProfile?.displayName ?? "" })}
        </h2>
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
    <div className="shell">
      <GlobalBanners />
      <main className="shell__screen">
        <h1 className="shell__title">{t("app.header.title")}</h1>
        <div ref={screenRef} className="shell__content" tabIndex={-1}>
          <ScreenContent state={state} retry={retry} />
        </div>
      </main>
      <footer className="shell__footer">{versionLabel(version)}</footer>
    </div>
  );
}
