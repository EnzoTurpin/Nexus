import { Banner } from "../../components/Banner";
import { FormError } from "../../components/FormError";
import { t } from "../../i18n/translate";
import type { Routine } from "../../types/Ipc.types";
import "./routines.css";

interface MissedRoutinesProps {
  readonly routines: {
    readonly missed: readonly Routine[];
    readonly error: unknown;
    readonly launch: (routine: Routine) => void;
    readonly dismiss: () => void;
  };
  /** NEXUS répond déjà : le bandeau reste, pour ne pas être annoncé de nouveau après la réponse. */
  readonly busy: boolean;
}

/** Routines qui ne sont pas parties à l'heure : l'utilisateur les lance ou les ignore. */
export function MissedRoutines({ routines, busy }: MissedRoutinesProps) {
  const { missed, error, launch, dismiss } = routines;
  if (missed.length === 0) return <FormError error={error} />;
  return (
    <>
      <FormError error={error} />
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
                  aria-disabled={busy}
                  aria-label={t("routines.missed.runNamed", { text: routine.text })}
                  onClick={() => {
                    if (!busy) launch(routine);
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
    </>
  );
}
