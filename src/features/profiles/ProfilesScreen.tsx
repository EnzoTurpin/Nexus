import { useState } from "react";

import { useAppContext } from "../../app/AppContext";
import { t } from "../../i18n/translate";
import { CreateProfileForm } from "./CreateProfileForm";
import { ProfileCard } from "./ProfileCard";
import "./profiles.css";

/** Choix du profil ; sans profil, directement la création du premier. */
export function ProfilesScreen() {
  const { state } = useAppContext();
  const [creating, setCreating] = useState(false);
  // Figé au montage : le premier profil créé ne doit pas démonter son formulaire avant
  // l'ouverture qui suit.
  const [first] = useState(() => state.profiles.length === 0);

  if (first || creating) {
    return (
      <CreateProfileForm
        first={first}
        onCancel={() => {
          setCreating(false);
        }}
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
          <ProfileCard key={profile.id} profile={profile} />
        ))}
      </ul>
      <button
        type="button"
        className="button button--quiet"
        onClick={() => {
          setCreating(true);
        }}
      >
        {t("profiles.create.open")}
      </button>
      <p className="profiles__note">{t("profiles.screen.sharedFiles")}</p>
    </section>
  );
}
