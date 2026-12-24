import { useCallback, useRef, useState } from "react";

import { type AsyncAction, useAsyncAction } from "../../hooks/useAsyncAction";
import type { ExclusiveRun } from "./pinDraft";
import { useRefusalFocus } from "./useRefusalFocus";
import { useUnknownPin } from "./useUnknownPin";

interface PinForm<A extends unknown[]> {
  readonly form: React.RefObject<HTMLFormElement | null>;
  readonly action: AsyncAction<A>;
  /** À appeler à chaque envoi, valide ou non : le focus suit alors la première erreur. */
  readonly tried: () => void;
}

/**
 * Envoi d'un formulaire du PIN : un seul à la fois dans la section (`exclusive`), puis `onDone`
 * une fois que le cœur l'a accepté ; le focus va à ce qui bloque après un refus.
 */
export function usePinForm<A extends unknown[]>(
  exclusive: ExclusiveRun,
  send: (...args: A) => Promise<void>,
  onDone: (...args: A) => void,
): PinForm<A> {
  const [attempt, setAttempt] = useState(0);
  const form = useRef<HTMLFormElement>(null);
  const run = useCallback(
    async (...args: A) => {
      await exclusive(() => send(...args));
      onDone(...args);
    },
    [exclusive, send, onDone],
  );
  const action = useAsyncAction(run);
  useUnknownPin(action.error, () => {
    form.current?.querySelector<HTMLElement>("input[type='password']")?.focus();
  });
  useRefusalFocus(form, attempt, action.error);
  const tried = useCallback(() => {
    setAttempt((count) => count + 1);
  }, []);
  return { form, action, tried };
}
