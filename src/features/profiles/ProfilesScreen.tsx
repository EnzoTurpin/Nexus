import { useCallback, useState } from "react";

import { useAppContext } from "../../app/AppContext";
import { t } from "../../i18n/translate";
import { CreateProfileForm } from "./CreateProfileForm";
import { ProfileCard } from "./ProfileCard";
import { useUnlock } from "./useUnlock";
import "./profiles.css";

/** Choix du profil ; sans profil, directement la création du premier. */
export function ProfilesScreen() {
  const { state, dispatch } = useAppContext();
  const [creating, setCreating] = useState(false);
  // Figé au montage : le premier profil créé ne doit pas démonter son formulaire avant
  // l'ouverture qui suit.
  const [first] = useState(() => state.profiles.length === 0);
  const { unlocking, trackedUnlock } = useTrackedUnlock();

  const openSettings = () => {
    dispatch({ type: "generalSettingsOpened" });
  };

  if (first || creating) {
    return (
      <CreateProfileForm
        first={first}
        onCancel={() => {
          setCreating(false);
        }}
        onSettings={openSettings}
      />
    );
  }

  return (
    <section className="profiles" aria-labelledby="profiles-title">
      <h2 id="profiles-title" className="screen__title">
        {t("profiles.screen.title")}
      </h2>
      <p className="profiles__subtitle">{t("profiles.screen.subtitle")}</p>
      <ul className="profiles__list">
        {state.profiles.map((profile) => (
          <ProfileCard key={profile.id} profile={profile} unlock={trackedUnlock} busy={unlocking} />
        ))}
      </ul>
      <ProfilesActions
        settingsDisabled={unlocking}
        onCreate={() => {
          setCreating(true);
        }}
        onSettings={openSettings}
      />
      <p className="profiles__note">{t("profiles.screen.sharedFiles")}</p>
    </section>
  );
}

interface ProfilesActionsProps {
  readonly settingsDisabled: boolean;
  readonly onCreate: () => void;
  readonly onSettings: () => void;
}

function ProfilesActions({ settingsDisabled, onCreate, onSettings }: ProfilesActionsProps) {
  return (
    <div className="profiles__actions">
      <button type="button" className="button button--quiet" onClick={onCreate}>
        {t("profiles.create.open")}
      </button>
      <button
        type="button"
        className="button button--quiet"
        disabled={settingsDisabled}
        onClick={onSettings}
      >
        {t("profiles.screen.settings")}
      </button>
    </div>
  );
}

/**
 * Déverrouillage qui compte les ouvertures en cours. Les paramètres restent fermés pendant ce
 * temps : la clé ne doit pas changer pendant que la session s'ouvre, ni l'écran des
 * paramètres disparaître sous la conversation.
 */
function useTrackedUnlock() {
  const unlock = useUnlock();
  const [unlocking, setUnlocking] = useState(0);
  const trackedUnlock = useCallback(
    async (id: string, pin: string | null) => {
      setUnlocking((count) => count + 1);
      try {
        await unlock(id, pin);
      } finally {
        setUnlocking((count) => count - 1);
      }
    },
    [unlock],
  );
  return { unlocking: unlocking > 0, trackedUnlock };
}
