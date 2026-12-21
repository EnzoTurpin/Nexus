import { useId } from "react";

import { PinField } from "../../components/PinField";
import { t } from "../../i18n/translate";

/** Preuve d'intention avant une réinitialisation : le PIN du profil ouvert, ou une case cochée. */
export interface Proof {
  readonly pin: string;
  readonly confirmed: boolean;
}

export const NO_PROOF: Proof = { pin: "", confirmed: false };

interface ResetProofProps {
  readonly hasPin: boolean;
  /** Profil visé, nommé dans la case à cocher. */
  readonly name: string;
  readonly proof: Proof;
  readonly error: string | null;
  readonly onChange: (proof: Proof) => void;
}

/**
 * Le profil ouvert redonne son PIN ; sans PIN, il coche une case qui nomme le profil visé, pour
 * qu'un clic égaré ne retire pas le PIN d'un proche.
 */
export function ResetProof({ hasPin, name, proof, error, onChange }: ResetProofProps) {
  const errorId = useId();
  if (hasPin) {
    return (
      <PinField
        label={t("pinSettings.reset.pinLabel")}
        value={proof.pin}
        onChange={(pin) => {
          onChange({ ...proof, pin });
        }}
        error={error}
      />
    );
  }
  return (
    <div className="field">
      <label className="choice__label">
        <input
          type="checkbox"
          checked={proof.confirmed}
          onChange={(event) => {
            onChange({ ...proof, confirmed: event.target.checked });
          }}
          aria-invalid={error === null ? undefined : true}
          aria-describedby={error === null ? undefined : errorId}
        />
        {t("pinSettings.reset.confirmLabel", { name })}
      </label>
      {error === null ? null : (
        <p id={errorId} className="field__error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}

/** Message d'erreur quand la preuve manque, sinon `null`. */
export function proofError(proof: Proof, hasPin: boolean): string | null {
  if (hasPin) return proof.pin === "" ? t("pinSettings.form.pinError") : null;
  return proof.confirmed ? null : t("pinSettings.reset.confirmError");
}
