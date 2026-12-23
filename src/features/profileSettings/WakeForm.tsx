import { type SubmitEvent, useCallback, useId } from "react";

import { FormError } from "../../components/FormError";
import { PinField } from "../../components/PinField";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { t } from "../../i18n/translate";
import { setWakeEnabled } from "../../services/voiceService";
import type { VoiceStatus, WakeStatus } from "../../types/Ipc.types";
import { ownPin } from "./pinDraft";
import { usePinEntry } from "./usePinEntry";

interface WakeFormProps {
  readonly status: VoiceStatus;
  readonly hasPin: boolean;
  /** Relit l'état de la voix. */
  readonly onChanged: () => Promise<VoiceStatus>;
  /** Télécharge ce qui manque. */
  readonly onDownload: () => void;
}

function useWakeForm({ status, hasPin, onChanged, onDownload }: WakeFormProps) {
  const change = useCallback(
    async (enabled: boolean, pin: string | null) => {
      await setWakeEnabled(enabled, pin);
      const updated = await onChanged();
      if (enabled && !updated.wake.installed) onDownload();
    },
    [onChanged, onDownload],
  );
  const action = useAsyncAction(change);
  const pin = usePinEntry(hasPin, action.error);

  const submit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (action.pending || pin.isMissing()) return;
    // Le PIN ne reste pas dans le formulaire une fois envoyé.
    pin.clear();
    action.run(!status.wake.enabled, ownPin(pin.value, hasPin));
  };
  return { pin, action, submit };
}

function stateText({ enabled, installed }: WakeStatus): string {
  if (!enabled) return t("voice.wake.off");
  return t(installed ? "voice.wake.on" : "voice.wake.missing");
}

/** Appel « Nexus » : le PIN est redemandé, puisqu'il laisse le micro ouvert. */
export function WakeForm(props: WakeFormProps) {
  const { status, hasPin } = props;
  const { pin, action, submit } = useWakeForm(props);
  const titleId = useId();
  const { enabled } = status.wake;
  return (
    <form className="pin-settings__fields" onSubmit={submit} noValidate aria-labelledby={titleId}>
      <h4 id={titleId} className="field__label wake__title">
        {t("voice.wake.title")}
      </h4>
      <p className="profile-settings__note">{t("voice.wake.note")}</p>
      <p aria-live="polite">{stateText(status.wake)}</p>
      {hasPin ? (
        <PinField
          label={t("voice.wake.pinLabel")}
          value={pin.value}
          onChange={pin.change}
          error={pin.error}
          inputRef={pin.input}
        />
      ) : null}
      <FormError error={action.error} />
      <div className="form-actions">
        <button
          type="submit"
          className={enabled ? "button button--quiet" : "button"}
          aria-disabled={action.pending}
        >
          {t(enabled ? "voice.wake.disable" : "voice.wake.enable")}
        </button>
      </div>
    </form>
  );
}
