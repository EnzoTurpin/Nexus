import { useCallback, useId, useState } from "react";

import { useAppContext } from "../../app/AppContext";
import { FormError } from "../../components/FormError";
import { SPEECH_VOICES } from "../../constants/SPEECH";
import { useAsyncAction } from "../../hooks/useAsyncAction";
import { t } from "../../i18n/translate";
import { previewVoice, setSpeech } from "../../services/voiceService";
import type { SpeechStatus } from "../../types/Ipc.types";

type SpeechChoice = Pick<SpeechStatus, "enabled" | "voice">;

const VOICES = Array.from({ length: SPEECH_VOICES }, (_, voice) => voice);

/** Choix enregistré dès qu'il change ; un échec remet le précédent. */
function useSpeechChoice(initial: SpeechChoice) {
  const [choice, setChoice] = useState(initial);
  const save = useCallback(async (next: SpeechChoice, previous: SpeechChoice) => {
    setChoice(next);
    try {
      await setSpeech(next.enabled, next.voice);
    } catch (error: unknown) {
      setChoice(previous);
      throw error;
    }
  }, []);
  const action = useAsyncAction(save);
  const change = (changed: Partial<SpeechChoice>) => {
    action.run({ ...choice, ...changed }, choice);
  };
  return { choice, change, pending: action.pending, error: action.error };
}

/** Écoute d'une voix ; elle peut échouer après avoir commencé, sans haut-parleur par exemple. */
function usePreview() {
  const { run, error } = useAsyncAction(previewVoice);
  const { speechFailure } = useAppContext().state;
  return { run, error: error ?? (speechFailure === null ? null : { code: speechFailure }) };
}

/** Lecture des réponses à voix haute : l'activer, et choisir la voix. */
export function SpeechForm({ initial }: { readonly initial: SpeechStatus }) {
  const { choice, change, pending, error } = useSpeechChoice(initial);
  const preview = usePreview();
  const id = useId();
  return (
    <fieldset className="choices" aria-busy={pending}>
      <legend className="field__label">{t("voice.speech.legend")}</legend>
      <label className="choice__label">
        <input
          type="checkbox"
          checked={choice.enabled}
          onChange={(event) => {
            change({ enabled: event.target.checked });
          }}
        />
        {t("voice.speech.enabled")}
      </label>
      <label className="field__label" htmlFor={id}>
        {t("voice.speech.voice")}
      </label>
      <div className="speech-voice">
        <select
          id={id}
          className="field__input"
          value={choice.voice}
          onChange={(event) => {
            change({ voice: Number(event.target.value) });
          }}
        >
          {VOICES.map((voice) => (
            <option key={voice} value={voice}>
              {t("voice.speech.option", { number: String(voice + 1) })}
            </option>
          ))}
        </select>
        <button
          type="button"
          className="button button--quiet"
          onClick={() => {
            preview.run(choice.voice);
          }}
        >
          {t("voice.speech.listen")}
        </button>
      </div>
      <FormError error={error ?? preview.error} />
    </fieldset>
  );
}
