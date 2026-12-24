import { t } from "../../i18n/translate";
import type { Routine } from "../../types/Ipc.types";
import { budgetText } from "../profileSettings/budgetFormat";
import { daysText, timeText } from "./schedule";

interface RoutineListProps {
  readonly routines: readonly Routine[];
  readonly pending: boolean;
  readonly onSetActive: (id: number, active: boolean) => void;
  readonly onDelete: (id: number) => void;
}

function summary({ days, minute, capMicros, active }: Routine): string {
  const text = t("routines.settings.summary", {
    days: daysText(days),
    time: timeText(minute),
    cap: budgetText(capMicros),
  });
  return active ? text : `${text} (${t("routines.settings.suspended")})`;
}

/** Routines du profil, chacune avec de quoi la suspendre ou la supprimer. */
export function RoutineList({ routines, pending, onSetActive, onDelete }: RoutineListProps) {
  if (routines.length === 0) return <p>{t("routines.settings.empty")}</p>;
  return (
    <ul className="routine-list">
      {routines.map((routine) => {
        const { id, text, active } = routine;
        const change = active ? "suspend" : "resume";
        return (
          <li key={id} className="routine-list__item">
            <span className="routine-list__text">
              {text}
              <span className="routine-list__summary">{summary(routine)}</span>
            </span>
            <button
              type="button"
              className="button button--quiet"
              aria-disabled={pending}
              aria-label={t(`routines.settings.${change}Named`, { text })}
              onClick={() => {
                onSetActive(id, !active);
              }}
            >
              {t(`routines.settings.${change}`)}
            </button>
            <button
              type="button"
              className="button button--quiet"
              aria-disabled={pending}
              aria-label={t("routines.settings.deleteNamed", { text })}
              onClick={() => {
                onDelete(id);
              }}
            >
              {t("routines.settings.delete")}
            </button>
          </li>
        );
      })}
    </ul>
  );
}
