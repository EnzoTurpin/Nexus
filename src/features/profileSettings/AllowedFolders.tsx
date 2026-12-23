import { t } from "../../i18n/translate";
import { fetchAllowedFolders } from "../../services/folderService";
import { AllowedFoldersForm } from "./AllowedFoldersForm";
import { LoadedSection } from "./LoadedSection";
import { SETTINGS_SECTIONS } from "./settingsSections";

/** Section des dossiers que ce profil ouvre à NEXUS (ADR-0018). */
export function AllowedFolders({ hasPin }: { readonly hasPin: boolean }) {
  return (
    <LoadedSection
      titleId={SETTINGS_SECTIONS.folders}
      title={t("profileSettings.folders.title")}
      note={t("profileSettings.folders.note")}
      loading={t("profileSettings.folders.loading")}
      retry={t("profileSettings.folders.retry")}
      load={fetchAllowedFolders}
    >
      {(folders, titleId) => (
        <AllowedFoldersForm initial={folders} hasPin={hasPin} labelledBy={titleId} />
      )}
    </LoadedSection>
  );
}
