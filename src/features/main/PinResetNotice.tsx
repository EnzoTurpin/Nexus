import { useState } from "react";

import { Banner } from "../../components/Banner";
import { LOCALE, TIME_ZONE } from "../../i18n/locale";
import { t } from "../../i18n/translate";
import type { PinReset, ProfileSummary } from "../../types/Ipc.types";

const DATE_FORMAT = new Intl.DateTimeFormat(LOCALE, {
  dateStyle: "long",
  timeStyle: "short",
  timeZone: TIME_ZONE,
});

/** Phrase d'une réinitialisation, avec le nom du profil qui l'a faite et sa date. */
export function pinResetText(reset: PinReset, profiles: readonly ProfileSummary[]): string {
  const author = profiles.find((profile) => profile.id === reset.resetBy);
  const name = author?.displayName ?? t("main.pinReset.unknownProfile");
  const at = new Date(reset.at);
  if (Number.isNaN(at.getTime())) return t("main.pinReset.noticeNoDate", { name });
  return t("main.pinReset.notice", { name, date: DATE_FORMAT.format(at) });
}

interface PinResetNoticeProps {
  readonly resets: readonly PinReset[];
  readonly profiles: readonly ProfileSummary[];
}

/**
 * Montre au profil la dernière réinitialisation de son PIN par un autre (ADR-0014), et combien
 * il y en a eu : le cœur garde tout l'historique.
 */
export function PinResetNotice({ resets, profiles }: PinResetNoticeProps) {
  const [dismissed, setDismissed] = useState(false);
  // Le cœur les envoie de la plus récente à la plus ancienne.
  const last = resets.at(0);
  if (dismissed || last === undefined) return null;

  return (
    <Banner
      tone="warning"
      onDismiss={() => {
        setDismissed(true);
      }}
    >
      {pinResetText(last, profiles)}
      {resets.length > 1 ? ` ${t("main.pinReset.count", { count: String(resets.length) })}` : null}
    </Banner>
  );
}
