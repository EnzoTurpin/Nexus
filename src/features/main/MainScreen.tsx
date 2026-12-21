import { useCallback } from "react";

import { useAppContext } from "../../app/AppContext";
import { FormError } from "../../components/FormError";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { t } from "../../i18n/translate";
import { lockProfile } from "../../services/profileService";
import type { ActiveProfile } from "../../types/Ipc.types";
import { ConversationHistory } from "../conversation/ConversationHistory";
import { PinResetNotice } from "./PinResetNotice";
import "./main.css";

/** Écran d'un profil ouvert : sa conversation, que l'envoi de messages complète en 5d. */
export function MainScreen({ profile }: { readonly profile: ActiveProfile }) {
  const { state, dispatch } = useAppContext();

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
      </header>
      <FormError error={action.error} />
      <PinResetNotice resets={profile.pinResets} profiles={state.profiles} />
      <ConversationHistory />
    </section>
  );
}
