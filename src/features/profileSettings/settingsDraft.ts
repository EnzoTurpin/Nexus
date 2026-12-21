import { t } from "../../i18n/translate";
import type { ProfileSettings, ProfileSettingsInput } from "../../types/Ipc.types";
import { hasDisplayNameLength } from "../profiles/displayName";
import { budgetText, parseBudget } from "./budgetFormat";

/** Réglages en cours de saisie ; le budget reste le texte tapé, en dollars. */
export interface Draft extends Omit<ProfileSettingsInput, "monthlyBudgetMicros"> {
  readonly budget: string;
  readonly pin: string;
}

export interface DraftErrors {
  readonly displayName: string | null;
  readonly budget: string | null;
  readonly pin: string | null;
}

export const NO_ERRORS: DraftErrors = { displayName: null, budget: null, pin: null };

export function draftFrom(settings: ProfileSettings): Draft {
  return {
    displayName: settings.displayName,
    autonomy: settings.autonomy,
    capabilities: settings.capabilities,
    budget: budgetText(settings.monthlyBudgetMicros),
    pin: "",
  };
}

/**
 * Budget à envoyer : celui du cœur tant que le champ n'a pas été retouché, pour ne jamais
 * arrondir ni refuser un budget enregistré autrement qu'au centime près.
 */
function budgetMicros(draft: Draft, saved: ProfileSettings): number | null | undefined {
  if (draft.budget === budgetText(saved.monthlyBudgetMicros)) return saved.monthlyBudgetMicros;
  const parsed = parseBudget(draft.budget);
  return parsed.valid ? parsed.micros : undefined;
}

/** Vérifie le brouillon avant l'envoi ; le cœur reste l'arbitre. */
export function draftErrors(draft: Draft, saved: ProfileSettings): DraftErrors {
  return {
    displayName: hasDisplayNameLength(draft.displayName)
      ? null
      : t("profileSettings.form.nameError"),
    budget: budgetMicros(draft, saved) === undefined ? t("profileSettings.budget.error") : null,
    pin: saved.hasPin && draft.pin === "" ? t("profileSettings.form.pinError") : null,
  };
}

/** Réglages envoyés au cœur ; `null` si le brouillon a une erreur. */
export function draftInput(draft: Draft, saved: ProfileSettings): ProfileSettingsInput | null {
  const monthlyBudgetMicros = budgetMicros(draft, saved);
  if (monthlyBudgetMicros === undefined || !hasDisplayNameLength(draft.displayName)) return null;
  const { autonomy, capabilities } = draft;
  return { displayName: draft.displayName.trim(), autonomy, capabilities, monthlyBudgetMicros };
}
