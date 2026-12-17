import { useAppVersion } from "./hooks/useAppVersion";
import { t } from "./i18n/translate";
import type { AsyncValue } from "./types/AsyncValue.types";

export function App() {
  const version = useAppVersion();

  return (
    <main className="app">
      <h1 className="app__title">{t("app.header.title")}</h1>
      <p className="app__status">{t("app.status.foundations")}</p>
      <p className="app__version" role="status">
        {versionLabel(version)}
      </p>
    </main>
  );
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
