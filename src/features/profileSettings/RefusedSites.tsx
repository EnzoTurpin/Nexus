import { t } from "../../i18n/translate";
import { fetchRefusedSites } from "../../services/siteService";
import { LoadedSection } from "./LoadedSection";
import { RefusedSitesForm } from "./RefusedSitesForm";
import { SETTINGS_SECTIONS } from "./settingsSections";

/** Section des sites où NEXUS n'agit jamais pour ce profil (ADR-0023). */
export function RefusedSites({ hasPin }: { readonly hasPin: boolean }) {
  return (
    <LoadedSection
      titleId={SETTINGS_SECTIONS.sites}
      title={t("profileSettings.sites.title")}
      note={t("profileSettings.sites.note")}
      loading={t("profileSettings.sites.loading")}
      retry={t("profileSettings.sites.retry")}
      load={fetchRefusedSites}
    >
      {(sites, titleId) => (
        <RefusedSitesForm initial={sites} hasPin={hasPin} labelledBy={titleId} />
      )}
    </LoadedSection>
  );
}
