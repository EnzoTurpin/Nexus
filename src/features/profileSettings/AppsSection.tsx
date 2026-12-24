import { t } from "../../i18n/translate";
import type { AppList } from "./appLists";
import { AppsForm } from "./AppsForm";
import { LoadedSection } from "./LoadedSection";

interface AppsSectionProps {
  readonly list: AppList;
  readonly hasPin: boolean;
}

/** Section d'une liste d'applications à cocher, lue à l'ouverture des réglages. */
export function AppsSection({ list, hasPin }: AppsSectionProps) {
  return (
    <LoadedSection
      titleId={list.titleId}
      title={t(list.texts.title)}
      note={t(list.texts.note)}
      loading={t("profileSettings.apps.loading")}
      retry={t(list.texts.retry)}
      load={list.load}
    >
      {(apps, titleId, reload) => (
        <AppsForm
          list={list}
          initial={apps}
          hasPin={hasPin}
          labelledBy={titleId}
          onReload={reload}
        />
      )}
    </LoadedSection>
  );
}
