import { type RefObject, useId, useState } from "react";

import { FormError } from "../../components/FormError";
import type { AsyncAction } from "../../hooks/useAsyncAction";
import { useFocusOnChange } from "../../hooks/useFocusOnChange";
import { t } from "../../i18n/translate";

interface DeleteApiKeyProps {
  /** Suppression auprès du cœur, tenue par le parent pour bloquer l'enregistrement pendant ce temps. */
  readonly removal: AsyncAction<[]>;
  /** Un enregistrement ou une suppression est en cours. */
  readonly busy: boolean;
}

/**
 * Suppression de la clé, confirmée en deux temps : elle coupe NEXUS pour tous les profils. Les
 * boutons occupés restent focalisables (`aria-disabled`) : le focus ne tombe pas sur `body`.
 */
export function DeleteApiKey({ removal, busy }: DeleteApiKeyProps) {
  const [confirming, setConfirming] = useState(false);
  // Le bouton qui remplace l'autre reçoit le focus : « Annuler » à la question, puis le bouton
  // de départ au retour.
  const focused = useFocusOnChange<HTMLButtonElement>(String(confirming));

  if (!confirming) {
    return (
      <button
        ref={focused}
        type="button"
        className="button button--quiet"
        aria-disabled={busy}
        onClick={() => {
          if (!busy) setConfirming(true);
        }}
      >
        {t("settings.apiKey.delete")}
      </button>
    );
  }

  return (
    <DeleteApiKeyConfirm
      removal={removal}
      busy={busy}
      cancelRef={focused}
      onCancel={() => {
        removal.clearError();
        setConfirming(false);
      }}
    />
  );
}

interface DeleteApiKeyConfirmProps extends DeleteApiKeyProps {
  /** « Annuler » reçoit le focus à l'ouverture de la question. */
  readonly cancelRef: RefObject<HTMLButtonElement | null>;
  readonly onCancel: () => void;
}

/** La question de la suppression, avec l'échec éventuel et ses deux réponses. */
function DeleteApiKeyConfirm({ removal, busy, cancelRef, onCancel }: DeleteApiKeyConfirmProps) {
  const questionId = useId();
  return (
    <div className="settings__confirm" role="group" aria-labelledby={questionId}>
      <p id={questionId} className="settings__question">
        {t("settings.apiKey.deleteQuestion")}
      </p>
      <FormError error={removal.error} />
      <div className="form-actions">
        <button
          ref={cancelRef}
          type="button"
          className="button button--quiet"
          aria-disabled={busy}
          onClick={() => {
            if (!busy) onCancel();
          }}
        >
          {t("settings.apiKey.deleteCancel")}
        </button>
        <button
          type="button"
          className="button"
          aria-disabled={busy}
          onClick={() => {
            if (!busy) removal.run();
          }}
        >
          {t(removal.pending ? "settings.apiKey.deleting" : "settings.apiKey.deleteConfirm")}
        </button>
      </div>
    </div>
  );
}
