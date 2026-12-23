import { errorMessage } from "../../i18n/errorMessage";
import { formatDollars } from "../../i18n/formatDollars";
import { t } from "../../i18n/translate";
import type { AsyncValue } from "../../types/AsyncValue.types";
import type { MonthlyUsage } from "../../types/Ipc.types";
import { SETTINGS_SECTIONS } from "./settingsSections";
import { monthLabel } from "./budgetFormat";

function spendingText(usage: MonthlyUsage): string {
  const month = monthLabel(usage.year, usage.month);
  const spent = formatDollars(usage.spentMicros);
  if (usage.budgetMicros === null) {
    return t("profileSettings.usage.withoutBudget", { month, spent });
  }
  return t("profileSettings.usage.withBudget", {
    month,
    spent,
    budget: formatDollars(usage.budgetMicros),
  });
}

const STATUS_KEYS = {
  alert: "profileSettings.usage.alert",
  exhausted: "profileSettings.usage.exhausted",
} as const;

function UsageContent({ usage }: { readonly usage: AsyncValue<MonthlyUsage> }) {
  switch (usage.status) {
    case "loading":
      return <p>{t("profileSettings.usage.loading")}</p>;
    case "error":
      return (
        <p role="alert">
          {t("profileSettings.usage.loadFailed", { reason: errorMessage(usage.error) })}
        </p>
      );
    case "ready":
      return (
        <>
          <p className="profile-settings__spent">{spendingText(usage.value)}</p>
          <p className="profile-settings__note">{t("profileSettings.usage.note")}</p>
        </>
      );
  }
}

/** Dépense du mois face au budget ; l'alerte ne repose pas sur la seule couleur. */
export function UsageSummary({ usage }: { readonly usage: AsyncValue<MonthlyUsage> }) {
  return (
    <section className="profile-settings__section" aria-labelledby={SETTINGS_SECTIONS.usage}>
      <h3 id={SETTINGS_SECTIONS.usage} className="profile-settings__heading" tabIndex={-1}>
        {t("profileSettings.usage.title")}
      </h3>
      <UsageContent usage={usage} />
      {/* Toujours présente : un budget atteint après un enregistrement est annoncé. */}
      <div role="status">
        {usage.status === "ready" && usage.value.status !== "under" ? (
          <p className="profile-settings__warning">{t(STATUS_KEYS[usage.value.status])}</p>
        ) : null}
      </div>
    </section>
  );
}
