import type { TranslationKey } from "../../i18n/fr";
import {
  fetchApplications,
  fetchControllableApplications,
  setBlockedApplications,
  setControlledApplications,
} from "../../services/applicationService";
import type { Application } from "../../types/Ipc.types";
import { SETTINGS_SECTIONS } from "./settingsSections";

/** Liste d'applications à cocher : ce qu'elle lit, ce qu'elle enregistre, et ses textes. */
export interface AppList {
  readonly titleId: string;
  readonly load: () => Promise<readonly Application[]>;
  readonly save: (ids: readonly string[], pin: string | null) => Promise<readonly Application[]>;
  readonly texts: Readonly<
    Record<
      "title" | "note" | "retry" | "search" | "count" | "more" | "pinLabel" | "save" | "saved",
      TranslationKey
    >
  >;
}

/** Applications que ce profil interdit à NEXUS d'ouvrir (ADR-0017). */
export const BLOCKED_APPS: AppList = {
  titleId: SETTINGS_SECTIONS.apps,
  load: fetchApplications,
  save: setBlockedApplications,
  texts: {
    title: "profileSettings.apps.title",
    note: "profileSettings.apps.note",
    search: "profileSettings.apps.search",
    retry: "profileSettings.apps.retry",
    count: "profileSettings.apps.count",
    more: "profileSettings.apps.more",
    pinLabel: "profileSettings.apps.pinLabel",
    save: "profileSettings.apps.save",
    saved: "profileSettings.apps.saved",
  },
};

/** Applications où ce profil laisse NEXUS agir au clavier et à la souris (ADR-0023). */
export const CONTROLLED_APPS: AppList = {
  titleId: SETTINGS_SECTIONS.control,
  load: fetchControllableApplications,
  save: setControlledApplications,
  texts: {
    title: "profileSettings.control.title",
    note: "profileSettings.control.note",
    search: "profileSettings.control.search",
    retry: "profileSettings.control.retry",
    count: "profileSettings.control.count",
    more: "profileSettings.control.more",
    pinLabel: "profileSettings.control.pinLabel",
    save: "profileSettings.control.save",
    saved: "profileSettings.control.saved",
  },
};
