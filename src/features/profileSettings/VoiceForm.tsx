import { FormError } from "../../components/FormError";
import { PinField } from "../../components/PinField";
import { formatMegabytes } from "../../i18n/formatMegabytes";
import { t } from "../../i18n/translate";
import type { VoiceStatus } from "../../types/Ipc.types";
import { SpeechForm } from "./SpeechForm";
import { WakeForm } from "./WakeForm";
import { useVoiceForm } from "./useVoiceForm";

interface VoiceFormProps {
  readonly initial: VoiceStatus;
  readonly hasPin: boolean;
  readonly labelledBy: string;
}

function stateText(status: VoiceStatus): string {
  if (!status.enabled) return t("voice.settings.off");
  if (status.receivedBytes !== null) {
    return t("voice.settings.progress", {
      received: formatMegabytes(status.receivedBytes),
      size: formatMegabytes(status.totalBytes),
    });
  }
  const size = formatMegabytes(status.missingBytes);
  if (!status.installed) return t("voice.settings.missing", { size });
  if (!status.speech.installed) return t("voice.settings.missingSpeech", { size });
  return t(status.shortcut ? "voice.settings.ready" : "voice.settings.noShortcut");
}

function toggleText(status: VoiceStatus): string {
  if (status.enabled) return t("voice.settings.disable");
  if (status.missingBytes === 0) return t("voice.settings.enable");
  return t("voice.settings.enableAndDownload", { size: formatMegabytes(status.missingBytes) });
}

interface DownloadProps {
  readonly status: VoiceStatus;
  readonly onStart: () => void;
  readonly onStop: () => void;
}

/** Téléchargement des fichiers de la voix : avancement, arrêt et reprise. */
function Download({ status, onStart, onStop }: DownloadProps) {
  const { enabled, missingBytes, receivedBytes, totalBytes, failure } = status;
  if (receivedBytes !== null) {
    return (
      <>
        <progress
          aria-label={t("voice.settings.progressLabel")}
          value={receivedBytes}
          max={totalBytes}
        />
        <button type="button" className="button button--quiet" onClick={onStop}>
          {t("voice.settings.stopDownload")}
        </button>
      </>
    );
  }
  if (!enabled || missingBytes === 0) return null;
  return (
    <>
      <FormError error={failure === null ? null : { code: failure }} />
      <button type="button" className="button" onClick={onStart}>
        {t("voice.settings.download", { size: formatMegabytes(missingBytes) })}
      </button>
    </>
  );
}

/** Voix du profil ouvert ; son PIN est redemandé pour l'activer ou la couper. */
export function VoiceForm({ initial, hasPin, labelledBy }: VoiceFormProps) {
  const { status, pin, action, submit, download, stopDownload, refresh } = useVoiceForm(
    initial,
    hasPin,
  );
  const { enabled, speech } = status;
  return (
    <>
      <form
        className="pin-settings__fields"
        onSubmit={submit}
        noValidate
        aria-labelledby={labelledBy}
      >
        {/* L'avancement change chaque seconde : seuls les autres états sont annoncés. */}
        <p aria-live={status.receivedBytes === null ? "polite" : "off"}>{stateText(status)}</p>
        <Download status={status} onStart={download} onStop={stopDownload} />
        {hasPin ? (
          <PinField
            label={t("voice.settings.pinLabel")}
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
            className={status.enabled ? "button button--quiet" : "button"}
            aria-disabled={action.pending}
          >
            {toggleText(status)}
          </button>
        </div>
      </form>
      {enabled && speech.installed ? <SpeechForm initial={speech} /> : null}
      {enabled && status.installed ? (
        <WakeForm status={status} hasPin={hasPin} onChanged={refresh} onDownload={download} />
      ) : null}
    </>
  );
}
