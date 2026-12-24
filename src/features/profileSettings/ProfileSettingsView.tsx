import { useCallback, useEffect, useRef } from "react";

import { useAppContext } from "../../app/AppContext";
import { useSettingsSetAside } from "../../hooks/useSettingsSetAside";
import { errorMessage } from "../../i18n/errorMessage";
import { t } from "../../i18n/translate";
import type { ActiveProfile, ProfileSettings } from "../../types/Ipc.types";
import { MemorySettings } from "../memories/MemorySettings";
import { RoutineSettings } from "../routines/RoutineSettings";
import { AllowedFolders } from "./AllowedFolders";
import { BLOCKED_APPS, CONTROLLED_APPS } from "./appLists";
import { AppsSection } from "./AppsSection";
import { PinSettings } from "./PinSettings";
import { RefusedSites } from "./RefusedSites";
import { SettingsForm } from "./SettingsForm";
import { SettingsNav } from "./SettingsNav";
import { UsageSummary } from "./UsageSummary";
import { useProfileSettingsData } from "./useProfileSettingsData";
import { VoiceSettings } from "./VoiceSettings";
import "./profileSettings.css";

/** Ce que NEXUS retient, et ce qu'il fait tout seul. */
function NexusSettings({ hasPin }: { readonly hasPin: boolean }) {
  return (
    <>
      <MemorySettings />
      <RoutineSettings hasPin={hasPin} />
    </>
  );
}

/** Ce que NEXUS peut atteindre sur le PC : dossiers, applications et sites. */
function PcSettings({ hasPin }: { readonly hasPin: boolean }) {
  return (
    <>
      <AllowedFolders hasPin={hasPin} />
      <AppsSection list={BLOCKED_APPS} hasPin={hasPin} />
      <AppsSection list={CONTROLLED_APPS} hasPin={hasPin} />
      <RefusedSites hasPin={hasPin} />
    </>
  );
}

/** Réglages du profil ouvert : consommation du mois, autonomie, capacités, budget et code PIN. */
export function ProfileSettingsView({ profile }: { readonly profile: ActiveProfile }) {
  const { dispatch } = useAppContext();
  const { settings, usage, reloadSettings, reloadUsage } = useProfileSettingsData();
  const title = useRef<HTMLHeadingElement>(null);

  const setAside = useSettingsSetAside();

  // À l'ouverture et au retour, le focus va au titre : le lecteur d'écran annonce la vue.
  useEffect(() => {
    if (!setAside) title.current?.focus();
  }, [setAside]);

  const saved = useCallback(
    (updated: ProfileSettings) => {
      dispatch({ type: "activeProfileRenamed", displayName: updated.displayName });
      reloadUsage();
    },
    [dispatch, reloadUsage],
  );

  return (
    <section className="profile-settings" aria-labelledby="profile-settings-title">
      <h2 ref={title} id="profile-settings-title" className="profile-settings__title" tabIndex={-1}>
        {t("profileSettings.view.title", { name: profile.displayName })}
      </h2>
      <SettingsNav
        usage={usage.status === "ready" ? usage.value : null}
        formShown={settings.status === "ready"}
      />
      <div className="profile-settings__sections">
        <UsageSummary usage={usage} />
        {settings.status === "loading" ? (
          <p role="status">{t("profileSettings.view.loading")}</p>
        ) : null}
        {settings.status === "error" ? (
          <div>
            <p role="alert">
              {t("profileSettings.view.loadFailed", { reason: errorMessage(settings.error) })}
            </p>
            <button type="button" className="button" onClick={reloadSettings}>
              {t("profileSettings.view.retry")}
            </button>
          </div>
        ) : null}
        {settings.status === "ready" ? (
          <SettingsForm settings={settings.value} hasPin={profile.hasPin} onSaved={saved} />
        ) : null}
        <VoiceSettings hasPin={profile.hasPin} />
        <NexusSettings hasPin={profile.hasPin} />
        <PcSettings hasPin={profile.hasPin} />
        <PinSettings profile={profile} />
      </div>
    </section>
  );
}
