import { useId } from "react";

import { t } from "../../i18n/translate";
import type { ProfileSummary } from "../../types/Ipc.types";

interface ResetTargetsProps {
  readonly targets: readonly ProfileSummary[];
  readonly chosen: ProfileSummary;
  readonly onChoose: (id: string) => void;
  /** Figé pendant un envoi : le bouton nomme toujours le profil visé. */
  readonly disabled: boolean;
}

/** Autres profils protégés par un PIN, au choix. */
export function ResetTargets({ targets, chosen, onChoose, disabled }: ResetTargetsProps) {
  const name = useId();
  return (
    <fieldset className="choices" disabled={disabled}>
      <legend className="field__label">{t("pinSettings.reset.targetLegend")}</legend>
      {targets.map((profile) => (
        <label key={profile.id} className="choice__label">
          <input
            type="radio"
            name={name}
            value={profile.id}
            checked={profile.id === chosen.id}
            onChange={() => {
              onChoose(profile.id);
            }}
          />
          {profile.displayName}
        </label>
      ))}
    </fieldset>
  );
}
