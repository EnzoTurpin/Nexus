import { type RefObject, useLayoutEffect, useRef } from "react";

import { FormError } from "../../components/FormError";
import type { TranslationKey } from "../../i18n/fr";
import { t } from "../../i18n/translate";
import { useHoldToTalk } from "./useHoldToTalk";
import type { Voice } from "./useVoice";

function stateKey({ phase, speaking, notice, shortcut }: Voice): TranslationKey {
  if (phase !== "idle") return `voice.state.${phase}`;
  if (speaking) return "voice.state.speaking";
  return notice ?? (shortcut ? "voice.state.hintShortcut" : "voice.state.hint");
}

interface QuietButtonProps {
  readonly label: TranslationKey;
  readonly onPress: () => void;
  /** Reçoit le focus quand ce bouton disparaît en l'ayant. */
  readonly next: RefObject<HTMLButtonElement | null>;
}

function QuietButton({ label, onPress, next }: QuietButtonProps) {
  const own = useRef<HTMLButtonElement>(null);
  // Une lecture finit aussi d'elle-même : le focus ne doit pas se perdre.
  useLayoutEffect(() => {
    const button = own.current;
    const heir = next.current;
    return () => {
      if (button !== null && button === document.activeElement) heir?.focus();
    };
  }, [next]);
  return (
    <button ref={own} type="button" className="button button--quiet" onClick={onPress}>
      {t(label)}
    </button>
  );
}

/** Bouton pour parler, témoin du micro et bouton pour faire taire NEXUS ; absents sans la voix. */
export function VoiceControls({ voice }: { readonly voice: Voice }) {
  const hold = useHoldToTalk(voice);
  const { ready, phase, speaking, error, cancel, silence } = voice;
  const talk = useRef<HTMLButtonElement>(null);
  // Un micro ouvert se montre toujours, même si la voix ne semblait pas prête.
  const active = phase !== "idle";
  if (!ready && !active && !speaking) return <FormError error={error} />;
  const open = phase === "opening" || phase === "listening";

  return (
    <div className="voice">
      <button
        ref={talk}
        type="button"
        className="button button--quiet voice__button"
        aria-disabled={phase === "writing"}
        {...hold}
      >
        {t(open ? "voice.button.finish" : "voice.button.talk")}
      </button>
      {active ? <QuietButton label="voice.button.cancel" onPress={cancel} next={talk} /> : null}
      {speaking ? <QuietButton label="voice.button.silence" onPress={silence} next={talk} /> : null}
      <p
        className={phase === "listening" ? "voice__state voice__state--open" : "voice__state"}
        role="status"
      >
        {error === null ? t(stateKey(voice)) : ""}
      </p>
      <FormError error={error} />
    </div>
  );
}
