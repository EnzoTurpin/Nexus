import { t } from "../../i18n/translate";
import type { PlanStep } from "../../types/Ipc.types";
import "./plan.css";

interface PlanStepsProps {
  readonly steps: readonly PlanStep[];
  /** NEXUS répond encore ; sinon, une étape « en cours » ne l'est plus. */
  readonly running: boolean;
}

/** Où en est le plan, pour les lecteurs d'écran. */
function progress({ steps, running }: PlanStepsProps): string {
  if (steps.length === 0) return "";
  if (steps.every(({ status }) => status === "done" || status === "dropped")) {
    return t("conversation.plan.finished");
  }
  if (!running) return t("conversation.plan.halted");
  const index = steps.findIndex(({ status }) => status === "doing");
  const step = steps[index];
  if (step === undefined) return "";
  return t("conversation.plan.current", {
    rank: String(index + 1),
    count: String(steps.length),
    text: step.text,
  });
}

function statusText(status: PlanStep["status"], running: boolean): string {
  if (status === "doing" && !running) return t("conversation.plan.interrupted");
  return t(`conversation.plan.${status}`);
}

/** Plan d'une demande en plusieurs étapes (ADR-0026), gardé jusqu'au message suivant. */
export function PlanSteps({ steps, running }: PlanStepsProps) {
  return (
    <>
      {/* Toujours présent : un lecteur d'écran n'annonce pas une zone qui apparaît avec son texte. */}
      <p className="visually-hidden" aria-live="polite" data-testid="plan-announcement">
        {progress({ steps, running })}
      </p>
      {steps.length === 0 ? null : (
        <section className="plan" aria-label={t("conversation.plan.label")}>
          <ol className="plan__steps">
            {steps.map((step, index) => (
              // Une étape n'a pas d'identité propre : sa place dans le plan la désigne.
              <li key={index} className={`plan__step plan__step--${step.status}`}>
                <span className="plan__status">{statusText(step.status, running)}</span>
                <span className="plan__text">{step.text}</span>
              </li>
            ))}
          </ol>
        </section>
      )}
    </>
  );
}
