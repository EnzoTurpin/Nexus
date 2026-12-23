import { useId, useRef } from "react";

import { NexusCore } from "../components/core/NexusCore";
import { useModal } from "../hooks/useModal";
import { t } from "../i18n/translate";
import { MicrophoneNotice } from "./MicrophoneNotice";
import "./emergencyStop.css";

/**
 * Confirme un arrêt d'urgence, sur n'importe quel écran (ADR-0021, D5). Elle ne dit que ce que
 * l'interface sait : l'arrêt a eu lieu. Échap ou « Fermer » la ferme.
 */
export function EmergencyStopDialog({ onDismiss }: { readonly onDismiss: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const close = useRef<HTMLButtonElement>(null);
  const titleId = useId();
  const { reopen } = useModal(dialog, close, onDismiss);

  return (
    <dialog
      ref={dialog}
      className="emergency-stop"
      aria-labelledby={titleId}
      onCancel={(event) => {
        event.preventDefault();
        onDismiss();
      }}
      onClose={reopen}
    >
      <NexusCore state="stopped" label={t("core.state.stopped")} className="emergency-stop__core" />
      <div className="emergency-stop__content">
        <div role="alert">
          <h2 id={titleId} className="emergency-stop__title">
            {t("app.emergency.stopped")}
          </h2>
        </div>
        <MicrophoneNotice />
        <button ref={close} type="button" className="button" onClick={onDismiss}>
          {t("app.banner.dismiss")}
        </button>
      </div>
    </dialog>
  );
}
