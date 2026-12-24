import { type KeyboardEvent, type Ref, type SubmitEvent, useEffect, useId, useState } from "react";

import { MAX_MESSAGE_CHARS } from "../../constants/MESSAGE";
import { t } from "../../i18n/translate";
import { type VoiceActivity, voiceActivityOf } from "./coreState";
import { useSharedMicrophone, useVoice } from "./useVoice";
import { VoiceControls } from "./VoiceControls";

interface ComposerProps {
  /** Une réponse s'écrit : le bouton devient « Arrêter ». */
  readonly busy: boolean;
  /** Historique pas encore lu, ou nouvelle conversation en cours d'ouverture : rien ne part. */
  readonly disabled: boolean;
  /** Envoie le message ; faux si le tour a échoué, et le texte revient alors dans le champ. */
  readonly onSend: (text: string, dictated: boolean) => Promise<boolean>;
  readonly onStop: () => void;
  /** Ce que fait la voix, pour le noyau ; doit rester la même fonction d'un rendu à l'autre. */
  readonly onVoice: (activity: VoiceActivity) => void;
  readonly inputRef?: Ref<HTMLTextAreaElement>;
}

/** Trop long pour le cœur, qui compte en caractères Unicode, pas en unités UTF-16. */
function isTooLong(text: string): boolean {
  // Un caractère prend une ou deux unités : le décompte exact, lent, ne sert qu'entre les deux bornes.
  if (text.length <= MAX_MESSAGE_CHARS) return false;
  return text.length > 2 * MAX_MESSAGE_CHARS || Array.from(text).length > MAX_MESSAGE_CHARS;
}

/** Brouillon, envoi et voix : un texte entendu part comme un message écrit. */
function useComposer({ busy, disabled, onSend, onVoice }: ComposerProps) {
  const [text, setText] = useState("");
  const tooLong = isTooLong(text);
  const canSend = !busy && !disabled && !tooLong && text.trim() !== "";

  const send = () => {
    if (!canSend) return;
    setText("");
    void onSend(text, false).then((sent) => {
      // Rendu seulement si rien n'a été tapé depuis : on n'écrase pas un nouveau brouillon.
      if (!sent) setText((draft) => (draft === "" ? text : draft));
    });
  };
  const voice = useVoice((heard, cutShort) => {
    // Écoute coupée par sa durée maximale, réponse en cours ou envoi en échec : le texte entendu attend à la suite du brouillon.
    const keep = () => {
      setText((draft) => (draft === "" ? heard : `${draft} ${heard}`));
    };
    if (cutShort || busy || disabled) {
      keep();
      return;
    }
    void onSend(heard, true).then((sent) => {
      if (!sent) keep();
    });
  });

  const activity = voiceActivityOf(voice);
  useSharedMicrophone(activity === "listening" || voice.wake === "listening");
  useEffect(() => {
    onVoice(activity);
  }, [activity, onVoice]);

  return { text, setText, tooLong, canSend, send, voice };
}

/** Saisie d'un message : Entrée envoie, Maj+Entrée va à la ligne. */
export function Composer(props: ComposerProps) {
  const { busy, disabled, onStop, inputRef } = props;
  const { text, setText, tooLong, canSend, send, voice } = useComposer(props);
  const id = useId();
  const buttonDisabled = !busy && !canSend;

  const onSubmit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (busy) onStop();
    else send();
  };

  return (
    <form className="composer" onSubmit={onSubmit}>
      <label className="composer__label" htmlFor={id}>
        {t("conversation.composer.label")}
      </label>
      <textarea
        ref={inputRef}
        id={id}
        className="composer__input"
        value={text}
        rows={2}
        disabled={disabled}
        aria-invalid={tooLong ? true : undefined}
        aria-describedby={tooLong ? `${id}-error` : undefined}
        onChange={(event) => {
          setText(event.target.value);
        }}
        onKeyDown={(event) => {
          if (sendsOnEnter(event)) send();
        }}
      />
      {tooLong ? <TooLong id={`${id}-error`} /> : null}
      <div className="composer__actions">
        <VoiceControls voice={voice} />
        <button type="submit" className="button" disabled={buttonDisabled}>
          {t(busy ? "conversation.composer.stop" : "conversation.composer.send")}
        </button>
      </div>
    </form>
  );
}

/** Entrée seule envoie ; elle n'insère alors pas de saut de ligne. */
function sendsOnEnter(event: KeyboardEvent<HTMLTextAreaElement>): boolean {
  // Pendant une saisie composée (accents, IME), Entrée valide le caractère, pas le message.
  if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing) return false;
  event.preventDefault();
  return true;
}

function TooLong({ id }: { readonly id: string }) {
  return (
    <p id={id} className="form-error" role="alert">
      {t("ipc.error.MESSAGE_TOO_LONG")}
    </p>
  );
}
