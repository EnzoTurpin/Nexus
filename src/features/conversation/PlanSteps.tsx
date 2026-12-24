import { t } from "../../i18n/translate";
import type { PlanStep } from "../../types/Ipc.types";
import "./plan.css";

/** Étape en cours, annoncée aux lecteurs d'écran ; vide quand aucune ne l'est. */
function currentStep(steps: readonly PlanStep[]): string {
  const index = steps.findIndex((step) => step.status === "doing");
  const step = steps[index];
  if (step === undefined) return "";
  return t("conversation.plan.current", {
    rank: String(index + 1),
    count: String(steps.length),
    text: step.text,
  });
}

/** Plan d'une demande en plusieurs étapes (ADR-0026), gardé jusqu'au message suivant. */
export function PlanSteps({ steps }: { readonly steps: readonly PlanStep[] }) {
  return (
    <section className="plan" aria-label={t("conversation.plan.label")}>
      <p className="visually-hidden" aria-live="polite">
        {currentStep(steps)}
      </p>
      <ol className="plan__steps">
        {steps.map((step, index) => (
          // Une étape n'a pas d'identité propre : sa place dans le plan la désigne.
          <li key={index} className={`plan__step plan__step--${step.status}`}>
            <span className="plan__status">{t(`conversation.plan.${step.status}`)}</span>
            <span className="plan__text">{step.text}</span>
          </li>
        ))}
      </ol>
    </section>
  );
}
