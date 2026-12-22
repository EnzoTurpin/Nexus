import { Banner } from "../../components/Banner";
import { FormError } from "../../components/FormError";
import { formatDateTime } from "../../i18n/formatDateTime";
import { t } from "../../i18n/translate";
import type { MissedReminder, MissedReminders } from "../../types/Ipc.types";
import { useMissedReminders } from "./useMissedReminders";

function summary({ total, reminders }: MissedReminders): string {
  if (total === 1) return t("main.missedReminders.one");
  const many = t("main.missedReminders.many", { count: String(total) });
  if (total <= reminders.length) return many;
  return `${many} ${t("main.missedReminders.shown", { count: String(reminders.length) })}`;
}

function itemText({ text, dueAt }: MissedReminder): string {
  const date = formatDateTime(dueAt);
  return date === null ? text : t("main.missedReminders.item", { date, text });
}

/** Rappels manqués du profil, montrés jusqu'à ce qu'il dise les avoir vus (ADR-0016, D7). */
export function MissedRemindersNotice({ profileId }: { readonly profileId: string }) {
  const { missed, error, acknowledge } = useMissedReminders(profileId);

  return (
    <>
      <FormError error={error} />
      {missed.reminders.length === 0 ? null : (
        <Banner
          tone="warning"
          dismissLabel={t("main.missedReminders.seen")}
          onDismiss={acknowledge}
          details={
            <ul className="missed-reminders">
              {missed.reminders.map((reminder) => (
                <li key={reminder.id}>{itemText(reminder)}</li>
              ))}
            </ul>
          }
        >
          {summary(missed)}
        </Banner>
      )}
    </>
  );
}
