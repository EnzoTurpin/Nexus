import { t } from "../../i18n/translate";
import { hasDisplayNameLength } from "./displayName";
import { isPinFormat } from "./pinFormat";

/** Création d'un profil en cours de saisie ; les PIN sont vidés à l'envoi. */
export interface Draft {
  readonly name: string;
  readonly pin: string;
  readonly confirmation: string;
}

export interface DraftErrors {
  readonly name: string | null;
  readonly pin: string | null;
  readonly confirmation: string | null;
}

export const NO_ERRORS: DraftErrors = { name: null, pin: null, confirmation: null };

/** Vérifie le brouillon avant l'envoi ; le cœur reste l'arbitre. */
export function draftErrors({ name, pin, confirmation }: Draft): DraftErrors {
  return {
    name: hasDisplayNameLength(name) ? null : t("profiles.create.nameError"),
    pin: pin === "" || isPinFormat(pin) ? null : t("ipc.error.INVALID_PIN_FORMAT"),
    confirmation: pin === confirmation ? null : t("profiles.create.pinMismatch"),
  };
}

export function hasErrors(errors: DraftErrors): boolean {
  return Object.values(errors).some((error) => error !== null);
}
