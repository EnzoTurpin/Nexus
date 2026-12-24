import { type SubmitEvent, useState } from "react";

import { useWipeWhenSetAside } from "../../hooks/useSettingsSetAside";
import { t } from "../../i18n/translate";
import { resetPin } from "../../services/profileService";
import type { ProfileSummary } from "../../types/Ipc.types";
import { PinFormFooter } from "./PinFormFooter";
import { type ExclusiveRun, ownPin } from "./pinDraft";
import { NO_PROOF, type Proof, ResetProof, proofError } from "./ResetProof";
import { ResetTargets } from "./ResetTargets";
import { usePinForm } from "./usePinForm";

function resetTarget(target: ProfileSummary, pin: string | null): Promise<void> {
  return resetPin(target.id, pin);
}

interface ResetPinFormProps {
  /** Autres profils protégés par un PIN ; au moins un. */
  readonly targets: readonly [ProfileSummary, ...ProfileSummary[]];
  /** Le profil ouvert a un PIN : il le redonne pour confirmer. */
  readonly hasPin: boolean;
  readonly busy: boolean;
  readonly exclusive: ExclusiveRun;
  readonly onReset: (target: ProfileSummary) => void;
}

/** Retire le PIN oublié d'un proche ; il le voit à sa prochaine ouverture (ADR-0013). */
export function ResetPinForm({ targets, hasPin, busy, exclusive, onReset }: ResetPinFormProps) {
  const [choice, setChoice] = useState(targets[0].id);
  const [proof, setProof] = useState<Proof>(NO_PROOF);
  const [error, setError] = useState<string | null>(null);
  const target = targetOf(targets, choice);
  const { form, action, tried } = usePinForm(exclusive, resetTarget, onReset);
  useWipeWhenSetAside(() => {
    setProof(NO_PROOF);
  });
  // Une saisie nouvelle, ou un autre profil visé, efface l'erreur et redemande la preuve.
  const edit = (next: Proof) => {
    setProof(next);
    setError(null);
  };

  const submit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (busy) return;
    const missing = proofError(proof, hasPin);
    tried();
    setError(missing);
    if (missing !== null) return;
    setProof(NO_PROOF);
    action.run(target, ownPin(proof.pin, hasPin));
  };

  return (
    <form ref={form} className="pin-settings__fields" onSubmit={submit} noValidate>
      <ResetTargets
        targets={targets}
        chosen={target}
        onChoose={(id) => {
          setChoice(id);
          edit(NO_PROOF);
        }}
        disabled={busy}
      />
      <ResetProof
        hasPin={hasPin}
        name={target.displayName}
        proof={proof}
        error={error}
        onChange={edit}
      />
      <PinFormFooter
        error={action.error}
        busy={busy}
        label={resetLabel(action.pending, target.displayName)}
        quiet
      />
    </form>
  );
}

function resetLabel(pending: boolean, name: string): string {
  return pending ? t("pinSettings.reset.submitting") : t("pinSettings.reset.submit", { name });
}

/** Profil choisi, ou le premier s'il a disparu de la liste (son PIN vient d'être retiré). */
function targetOf(
  targets: readonly [ProfileSummary, ...ProfileSummary[]],
  choice: string,
): ProfileSummary {
  return targets.find((profile) => profile.id === choice) ?? targets[0];
}
