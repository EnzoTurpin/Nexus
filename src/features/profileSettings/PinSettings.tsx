import { useAppContext } from "../../app/AppContext";
import { t } from "../../i18n/translate";
import type { ActiveProfile } from "../../types/Ipc.types";
import { ChangePinForm } from "./ChangePinForm";
import { RemovePinForm } from "./RemovePinForm";
import { ResetPinSection } from "./ResetPinSection";
import { SETTINGS_SECTIONS } from "./settingsSections";
import { usePinSection } from "./usePinSection";

/**
 * Code PIN du profil ouvert (poser, changer, retirer) et réinitialisation de celui d'un autre
 * profil. Le cœur redemande le PIN du profil ouvert à chaque fois (ADR-0013).
 */
export function PinSettings({ profile }: { readonly profile: ActiveProfile }) {
  const { state } = useAppContext();
  const { notice, heading, shared, changed, removed, reset } = usePinSection();
  const targets = state.profiles.filter((other) => other.id !== profile.id && other.hasPin);

  return (
    <section className="profile-settings__section" aria-labelledby={SETTINGS_SECTIONS.pin}>
      <h3
        ref={heading}
        id={SETTINGS_SECTIONS.pin}
        className="profile-settings__heading"
        tabIndex={-1}
      >
        {t("pinSettings.section.title")}
      </h3>
      <p className="profile-settings__note">
        {t(profile.hasPin ? "pinSettings.section.withPin" : "pinSettings.section.withoutPin")}
      </p>
      <p className="profile-settings__saved" role="status">
        {notice}
      </p>
      <ChangePinForm hasPin={profile.hasPin} onChanged={changed} {...shared} />
      {profile.hasPin ? <RemovePinForm onRemoved={removed} {...shared} /> : null}
      <ResetPinSection targets={targets} hasPin={profile.hasPin} onReset={reset} {...shared} />
    </section>
  );
}
