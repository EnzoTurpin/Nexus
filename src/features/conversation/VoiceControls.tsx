import { useRef } from "react";

import { FormError } from "../../components/FormError";
import type { TranslationKey } from "../../i18n/fr";
import { t } from "../../i18n/translate";
import { useHoldToTalk } from "./useHoldToTalk";
import type { Voice } from "./useVoice";

function stateKey({ phase, notice, shortcut }: Voice): TranslationKey {
  if (phase !== "idle") return `voice.state.${phase}`;
  return notice ?? (shortcut ? "voice.state.hintShortcut" : "voice.state.hint");
}

/** Bouton pour parler et témoin du micro ; absent tant que la voix n'est pas prête. */
export function VoiceControls({ voice }: { readonly voice: Voice }) {
  const hold = useHoldToTalk(voice);
  const { ready, phase, error, cancel } = voice;
  const talk = useRef<HTMLButtonElement>(null);
  // Un micro ouvert se montre toujours, même si la voix ne semblait pas prête.
  const active = phase !== "idle";
  if (!ready && !active) return <FormError error={error} />;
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
      {!active ? null : (
        <button
          type="button"
          className="button button--quiet"
          onClick={() => {
            // Ce bouton va disparaître : le focus revient à celui qui reste.
            talk.current?.focus();
            cancel();
          }}
        >
          {t("voice.button.cancel")}
        </button>
      )}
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
