import { formatDollars } from "../../i18n/formatDollars";
import { t } from "../../i18n/translate";
import type { DaySummary, MonthlyUsage } from "../../types/Ipc.types";
import { reminderTime, taskDay } from "./dayFormat";
import { useDaySummary } from "./useDaySummary";
import "./day.css";

interface Satellite {
  readonly kind: "reminder" | "tasks" | "budget";
  readonly value: string;
  readonly detail: string;
}

function reminderSatellite(summary: DaySummary): Satellite | null {
  if (summary.nextReminder === null) return null;
  const value = reminderTime(summary.nextReminder.dueAt, new Date());
  const detail = t("day.reminder.detail", { text: summary.nextReminder.text });
  return value === null ? null : { kind: "reminder", value, detail };
}

function tasksSatellite({ openTasks, nextTaskDue }: DaySummary): Satellite | null {
  if (openTasks === 0) return null;
  const single = openTasks === 1;
  const date = nextTaskDue === null ? null : taskDay(nextTaskDue);
  return {
    kind: "tasks",
    value: single ? t("day.tasks.one") : t("day.tasks.many", { count: String(openTasks) }),
    detail:
      date === null
        ? t("day.tasks.noDue")
        : t(single ? "day.tasks.oneDue" : "day.tasks.manyDue", { date }),
  };
}

function budgetSatellite({ spentMicros, budgetMicros }: MonthlyUsage): Satellite {
  return {
    kind: "budget",
    value: formatDollars(spentMicros),
    detail:
      budgetMicros === null
        ? t("day.budget.withoutBudget")
        : t("day.budget.withBudget", { budget: formatDollars(budgetMicros) }),
  };
}

interface DaySatellitesProps {
  /** Tour en cours ou conversation cachée : la lecture attend, puis reprend à jour. */
  readonly paused: boolean;
}

/** Prochain rappel, tâches à faire et dépense du mois, autour du noyau (ADR-0021, D8). */
export function DaySatellites({ paused }: DaySatellitesProps) {
  const { summary, usage } = useDaySummary(paused);
  const satellites = [
    summary === null ? null : reminderSatellite(summary),
    summary === null ? null : tasksSatellite(summary),
    usage === null ? null : budgetSatellite(usage),
  ].filter((satellite) => satellite !== null);
  if (satellites.length === 0) return null;

  return (
    <ul className="day" aria-label={t("day.list.label")}>
      {satellites.map(({ kind, value, detail }) => (
        <li key={kind} className={`day__item day__item--${kind}`}>
          <p className="day__value">{value}</p>
          <p className="day__detail">{detail}</p>
        </li>
      ))}
    </ul>
  );
}
