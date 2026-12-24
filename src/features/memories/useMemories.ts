import { useCallback, useEffect, useRef, useState } from "react";

import { useAsyncAction } from "../../hooks/useAsyncAction";
import { correctMemory, forgetMemory } from "../../services/memoryService";
import type { Memory } from "../../types/Ipc.types";

/** Issue du dernier changement, annoncée sous la liste. */
export type MemoryChange = "corrected" | "forgotten";

/** Souvenirs du profil, et ce que la personne vient d'y changer. */
export function useMemories(initial: readonly Memory[]) {
  const [memories, setMemories] = useState(initial);
  // Un objet neuf à chaque changement : deux oublis de suite ramènent le focus deux fois.
  const [change, setChange] = useState<{ readonly kind: MemoryChange } | null>(null);
  const area = useRef<HTMLDivElement>(null);

  const send = useCallback(async (memory: Memory, content: string | null) => {
    setChange(null);
    if (content === null) {
      setMemories(await forgetMemory(memory));
      setChange({ kind: "forgotten" });
    } else {
      setMemories(await correctMemory(memory, content));
      setChange({ kind: "corrected" });
    }
  }, []);
  const action = useAsyncAction(send);

  // La ligne a disparu ou changé de place : le focus va à la liste, pas à body.
  useEffect(() => {
    if (change !== null) area.current?.focus();
  }, [change]);

  return { memories, change: change?.kind ?? null, area, action };
}
