import { useEffect, useId, useRef, useState } from "react";

import { trackAsync } from "../../hooks/trackAsync";
import { errorMessage } from "../../i18n/errorMessage";
import { t } from "../../i18n/translate";
import { fetchApplications } from "../../services/applicationService";
import type { AsyncValue } from "../../types/AsyncValue.types";
import type { Application } from "../../types/Ipc.types";
import { BlockedAppsForm } from "./BlockedAppsForm";

/** Section des applications que ce profil interdit à NEXUS d'ouvrir (ADR-0017). */
export function BlockedApps({ hasPin }: { readonly hasPin: boolean }) {
  const [apps, setApps] = useState<AsyncValue<readonly Application[]>>({ status: "loading" });
  const [attempt, setAttempt] = useState(0);
  const title = useRef<HTMLHeadingElement>(null);
  const titleId = useId();

  useEffect(() => trackAsync(fetchApplications, setApps), [attempt]);

  const reload = () => {
    // Le bouton pressé disparaît : le focus revient au titre de la section.
    title.current?.focus();
    setApps({ status: "loading" });
    setAttempt((count) => count + 1);
  };

  return (
    <section className="profile-settings__section" aria-labelledby={titleId}>
      <h3 ref={title} id={titleId} className="profile-settings__heading" tabIndex={-1}>
        {t("profileSettings.apps.title")}
      </h3>
      <p className="profile-settings__note">{t("profileSettings.apps.note")}</p>
      {apps.status === "loading" ? <p role="status">{t("profileSettings.apps.loading")}</p> : null}
      {apps.status === "error" ? (
        <div>
          <p role="alert">{errorMessage(apps.error)}</p>
          <button type="button" className="button" onClick={reload}>
            {t("profileSettings.apps.retry")}
          </button>
        </div>
      ) : null}
      {apps.status === "ready" ? (
        <BlockedAppsForm
          initial={apps.value}
          hasPin={hasPin}
          labelledBy={titleId}
          onReload={reload}
        />
      ) : null}
    </section>
  );
}
