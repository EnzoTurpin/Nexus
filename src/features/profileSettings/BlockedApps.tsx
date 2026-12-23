import { t } from "../../i18n/translate";
import { fetchApplications } from "../../services/applicationService";
import { BlockedAppsForm } from "./BlockedAppsForm";
import { LoadedSection } from "./LoadedSection";
import { SETTINGS_SECTIONS } from "./settingsSections";

/** Section des applications que ce profil interdit à NEXUS d'ouvrir (ADR-0017). */
export function BlockedApps({ hasPin }: { readonly hasPin: boolean }) {
  return (
    <LoadedSection
      titleId={SETTINGS_SECTIONS.apps}
      title={t("profileSettings.apps.title")}
      note={t("profileSettings.apps.note")}
      loading={t("profileSettings.apps.loading")}
      retry={t("profileSettings.apps.retry")}
      load={fetchApplications}
    >
      {(apps, titleId, reload) => (
        <BlockedAppsForm initial={apps} hasPin={hasPin} labelledBy={titleId} onReload={reload} />
      )}
    </LoadedSection>
  );
}
