import { useCallback } from "react";

import { useAppContext } from "../../app/AppContext";
import type { MainView } from "../../app/appReducer";
import { MicrophoneNotice } from "../../app/MicrophoneNotice";
import { FormError } from "../../components/FormError";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { useSettingsSetAside } from "../../hooks/useSettingsSetAside";
import { t } from "../../i18n/translate";
import { lockProfile } from "../../services/profileService";
import type { ActiveProfile } from "../../types/Ipc.types";
import { ConversationView } from "../conversation/ConversationView";
import { ProfileSettingsView } from "../profileSettings/ProfileSettingsView";
import { MissedRemindersNotice } from "./MissedRemindersNotice";
import { PinResetNotice } from "./PinResetNotice";
import "./main.css";

/**
 * Écran d'un profil ouvert : sa conversation avec NEXUS, ou ses réglages. La conversation reste
 * montée sous les réglages : une réponse en cours continue de s'écrire.
 */
export function MainScreen({ profile }: { readonly profile: ActiveProfile }) {
  const { state, dispatch } = useAppContext();
  const view = state.screen.name === "main" ? state.screen.view : "chat";

  const lock = useCallback(async () => {
    await lockProfile();
    dispatch({ type: "profileLocked" });
  }, [dispatch]);
  const action = useAsyncAction(lock);

  return (
    <section className="main-screen" aria-labelledby="main-title">
      <header className="main-screen__header">
        <h2 id="main-title" className="screen__title">
          {t("main.header.greeting", { name: profile.displayName })}
        </h2>
        <div className="main-screen__actions">
          <button
            type="button"
            className="button button--quiet"
            onClick={() => {
              dispatch({ type: "viewChanged", view: view === "chat" ? "settings" : "chat" });
            }}
          >
            {t(view === "chat" ? "profileSettings.view.open" : "profileSettings.view.back")}
          </button>
          <button
            type="button"
            className="button button--quiet"
            onClick={() => {
              action.run();
            }}
            disabled={action.pending}
          >
            {t(action.pending ? "main.header.switching" : "main.header.switchProfile")}
          </button>
        </div>
      </header>
      <div className="main-screen__notices">
        {/* Le témoin de la conversation est masqué avec elle. */}
        {view === "chat" ? null : <MicrophoneNotice />}
        <FormError error={action.error} />
        <PinResetNotice resets={profile.pinResets} profiles={state.profiles} />
        <MissedRemindersNotice profileId={profile.id} />
      </div>
      <MainViews profile={profile} view={view} />
    </section>
  );
}

/** Les deux vues ; celle qui n'est pas affichée garde ce qui y était commencé. */
function MainViews({ profile, view }: { profile: ActiveProfile; view: MainView }) {
  const setAside = useSettingsSetAside();
  return (
    <>
      <div className="main-screen__view" hidden={view !== "chat"}>
        <ConversationView />
      </div>
      {view === "settings" || setAside ? (
        <div className="main-screen__view" hidden={view !== "settings"}>
          <ProfileSettingsView profile={profile} />
        </div>
      ) : null}
    </>
  );
}
