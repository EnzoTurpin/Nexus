import { type KeyboardEvent, type MouseEvent, type PointerEvent, useRef } from "react";

import type { Voice } from "./useVoice";

/** Un appui plus bref laisse le micro ouvert jusqu'au prochain, pour qui ne peut pas maintenir. */
const TAP_MS = 400;

const isTalkKey = (key: string) => key === " " || key === "Enter";

/** Appui et relâchement, d'où qu'ils viennent ; un appui pendant l'écoute la termine. */
function usePress({ phase, start, finish }: Voice) {
  const pressedAtRef = useRef<number | null>(null);

  const press = (at: number) => {
    if (phase === "writing") return;
    if (phase !== "idle") {
      pressedAtRef.current = null;
      finish();
      return;
    }
    pressedAtRef.current = at;
    start();
  };
  const release = (at: number) => {
    if (pressedAtRef.current === null) return;
    const held = at - pressedAtRef.current;
    pressedAtRef.current = null;
    if (held >= TAP_MS) finish();
  };
  return { pressedAtRef, press, release };
}

/** Gestes du bouton : maintenir pour parler, ou un appui bref puis un second pour finir. */
export function useHoldToTalk(voice: Voice) {
  const { phase, finish, cancel } = voice;
  const { pressedAtRef, press, release } = usePress(voice);

  return {
    onPointerDown: (event: PointerEvent<HTMLButtonElement>) => {
      if (event.button !== 0) return;
      // Le relâchement arrive au bouton même si le pointeur en est sorti.
      event.currentTarget.setPointerCapture(event.pointerId);
      press(event.timeStamp);
    },
    onPointerUp: (event: PointerEvent<HTMLButtonElement>) => {
      release(event.timeStamp);
    },
    onPointerCancel: () => {
      if (pressedAtRef.current === null) return;
      pressedAtRef.current = null;
      cancel();
    },
    onKeyDown: (event: KeyboardEvent<HTMLButtonElement>) => {
      if (event.key === "Escape" && phase !== "idle") cancel();
      if (!isTalkKey(event.key)) return;
      event.preventDefault();
      if (!event.repeat) press(event.timeStamp);
    },
    onKeyUp: (event: KeyboardEvent<HTMLButtonElement>) => {
      if (!isTalkKey(event.key)) return;
      event.preventDefault();
      release(event.timeStamp);
    },
    // Commande vocale, lecteur d'écran ou contacteur : un clic sans souris ni touche.
    onClick: (event: MouseEvent<HTMLButtonElement>) => {
      if (event.detail !== 0) return;
      press(event.timeStamp);
      pressedAtRef.current = null;
    },
    // La touche relâchée ailleurs n'arriverait jamais au bouton : le micro ne reste pas ouvert.
    onBlur: () => {
      if (pressedAtRef.current === null) return;
      pressedAtRef.current = null;
      finish();
    },
  };
}
