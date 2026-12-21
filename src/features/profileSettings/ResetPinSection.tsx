import { t } from "../../i18n/translate";
import type { ProfileSummary } from "../../types/Ipc.types";
import type { ExclusiveRun } from "./pinDraft";
import { ResetPinForm } from "./ResetPinForm";

interface ResetPinSectionProps {
  readonly targets: readonly ProfileSummary[];
  readonly hasPin: boolean;
  readonly busy: boolean;
  readonly exclusive: ExclusiveRun;
  readonly onReset: (target: ProfileSummary) => void;
}

/** Réinitialisation du PIN d'un autre profil, ou ce qui l'empêche. */
export function ResetPinSection({ targets, ...form }: ResetPinSectionProps) {
  return (
    <div className="pin-settings__form">
      <h4 className="pin-settings__subheading">{t("pinSettings.reset.title")}</h4>
      <p className="profile-settings__note">{t("pinSettings.reset.hint")}</p>
      {isNonEmpty(targets) ? (
        <ResetPinForm targets={targets} {...form} />
      ) : (
        <p className="profile-settings__note">{t("pinSettings.reset.none")}</p>
      )}
    </div>
  );
}

function isNonEmpty<T>(items: readonly T[]): items is readonly [T, ...T[]] {
  return items.length > 0;
}
