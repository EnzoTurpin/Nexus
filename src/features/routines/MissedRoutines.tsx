import { Banner } from "../../components/Banner";
import { FormError } from "../../components/FormError";
import { t } from "../../i18n/translate";
import type { Routine } from "../../types/Ipc.types";
import { useDueRoutines } from "./useDueRoutines";
import "./routines.css";

interface MissedRoutinesProps {
  /** NEXUS peut répondre : historique lu, aucun tour en cours. */
  readonly idle: boolean;
  readonly run: (routine: Routine) => void;
}

/** Lance les routines à l'heure ; celles qui l'ont manquée attendent que l'utilisateur décide. */
export function MissedRoutines({ idle, run }: MissedRoutinesProps) {
  const { missed, error, dismiss } = useDueRoutines(idle, run);
  return (
    <>
      <FormError error={error} />
      {missed.length === 0 || !idle ? null : (
        <Banner
          tone="info"
          dismissLabel={t("routines.missed.dismiss")}
          onDismiss={dismiss}
          details={
            <ul className="routine-list">
              {missed.map((routine) => (
                <li key={routine.id} className="routine-list__item">
                  <span className="routine-list__text">{routine.text}</span>
                  <button
                    type="button"
                    className="button button--quiet"
                    aria-label={t("routines.missed.runNamed", { text: routine.text })}
                    onClick={() => {
                      run(routine);
                    }}
                  >
                    {t("routines.missed.run")}
                  </button>
                </li>
              ))}
            </ul>
          }
        >
          {missed.length === 1
            ? t("routines.missed.one")
            : t("routines.missed.many", { count: String(missed.length) })}
        </Banner>
      )}
    </>
  );
}
