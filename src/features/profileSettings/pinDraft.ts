import { t } from "../../i18n/translate";
import { toIpcFailure } from "../../services/ipc/IpcFailure";
import { isPinFormat } from "../profiles/pinFormat";

/** Changement de PIN en cours de saisie ; tout est vidé à l'envoi. */
export interface PinDraft {
  readonly current: string;
  readonly next: string;
  readonly confirmation: string;
}

export interface PinDraftErrors {
  readonly current: string | null;
  readonly next: string | null;
  readonly confirmation: string | null;
}

export const EMPTY_PIN_DRAFT: PinDraft = { current: "", next: "", confirmation: "" };

export const NO_PIN_ERRORS: PinDraftErrors = { current: null, next: null, confirmation: null };

/** Vérifie le brouillon avant l'envoi ; le cœur reste l'arbitre du PIN actuel. */
export function pinDraftErrors(draft: PinDraft, hasPin: boolean): PinDraftErrors {
  return {
    current: hasPin && draft.current === "" ? t("pinSettings.change.currentError") : null,
    next: isPinFormat(draft.next) ? null : t("ipc.error.INVALID_PIN_FORMAT"),
    // L'écart ne compte qu'une fois le nouveau PIN bien formé : un seul message à la fois.
    confirmation:
      !isPinFormat(draft.next) || draft.next === draft.confirmation
        ? null
        : t("pinSettings.change.mismatch"),
  };
}

export function hasPinErrors(errors: PinDraftErrors): boolean {
  return Object.values(errors).some((error) => error !== null);
}

/** PIN d'un champ seul : `null` quand le profil n'en a pas, il n'est alors pas demandé. */
export function ownPin(pin: string, hasPin: boolean): string | null {
  return hasPin ? pin : null;
}

const PIN_REFUSALS: readonly string[] = ["PIN_REJECTED", "PIN_LOCKED", "INVALID_PIN_FORMAT"];

/** Le cœur refuse le PIN saisi : le champ vidé est à retaper. */
export function isPinRefusal(error: unknown): boolean {
  return error !== null && PIN_REFUSALS.includes(toIpcFailure(error).code);
}

/** Le cœur compare le PIN reçu à celui du profil, qui en a donc un. */
export function isPinExpected(error: unknown): boolean {
  return error !== null && ["PIN_REJECTED", "PIN_LOCKED"].includes(toIpcFailure(error).code);
}

/**
 * Envoi d'un formulaire du PIN, un seul à la fois dans la section : deux changements croisés
 * laisseraient l'interface en désaccord avec le cœur sur l'existence du PIN.
 */
export type ExclusiveRun = (task: () => Promise<void>) => Promise<void>;
