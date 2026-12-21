import { useCallback, useEffect, useRef, useState } from "react";

export interface AsyncAction<A extends unknown[]> {
  /** Lance l'action ; ignorée tant que la précédente n'a pas fini. */
  readonly run: (...args: A) => void;
  readonly pending: boolean;
  /** Dernier échec, effacé au lancement suivant. */
  readonly error: unknown;
  readonly clearError: () => void;
}

/**
 * Action asynchrone d'un formulaire (envoi au cœur) : état « en cours », dernier échec, et
 * aucune mise à jour après le démontage.
 */
export function useAsyncAction<A extends unknown[]>(
  action: (...args: A) => Promise<void>,
): AsyncAction<A> {
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const mounted = useRef(true);
  const running = useRef(false);

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  const run = useCallback(
    (...args: A) => {
      if (running.current) return;
      running.current = true;
      setPending(true);
      setError(null);
      action(...args)
        .catch((failure: unknown) => {
          if (mounted.current) setError(failure);
        })
        .finally(() => {
          running.current = false;
          if (mounted.current) setPending(false);
        });
    },
    [action],
  );

  const clearError = useCallback(() => {
    setError(null);
  }, []);

  return { run, pending, error, clearError };
}
