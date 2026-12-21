import { useCallback, useEffect, useState } from "react";

import { fetchConversationHistory } from "../../services/turnService";
import type { HistoryEntry } from "../../types/Ipc.types";

export type HistoryState =
  | { readonly status: "loading" }
  | { readonly status: "ready"; readonly entries: readonly HistoryEntry[] }
  | { readonly status: "failed"; readonly error: unknown };

/** Historique de la conversation ouverte, lu au montage et relu sur demande. */
export function useConversationHistory(): { state: HistoryState; reload: () => void } {
  const [state, setState] = useState<HistoryState>({ status: "loading" });
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let mounted = true;
    fetchConversationHistory().then(
      (entries) => {
        if (mounted) setState({ status: "ready", entries });
      },
      (error: unknown) => {
        if (mounted) setState({ status: "failed", error });
      },
    );
    return () => {
      mounted = false;
    };
  }, [attempt]);

  const reload = useCallback(() => {
    setState({ status: "loading" });
    setAttempt((count) => count + 1);
  }, []);

  return { state, reload };
}
