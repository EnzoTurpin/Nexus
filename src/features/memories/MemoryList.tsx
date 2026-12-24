import { useEffect, useRef, useState } from "react";

import { t } from "../../i18n/translate";
import type { Memory } from "../../types/Ipc.types";
import { MemoryItem } from "./MemoryItem";
import { firstRows, MEMORIES_PAGE, rowsOf } from "./memoryView";

interface MemoryListProps {
  readonly memories: readonly Memory[];
  readonly pending: boolean;
  /** `null` pour oublier. */
  readonly onChange: (memory: Memory, content: string | null) => void;
  readonly onBusy: (id: number, busy: boolean) => void;
}

/**
 * Souvenirs, page par page. Une seule liste, groupes compris : une ligne qui change de groupe garde le
 * texte en cours de correction.
 */
export function MemoryList({ memories, pending, onChange, onBusy }: MemoryListProps) {
  const [count, setCount] = useState(MEMORIES_PAGE);
  const list = useRef<HTMLUListElement>(null);
  const firstAdded = useRef<number | null>(null);
  const rows = rowsOf(memories);
  const shown = firstRows(rows, count);

  // Le bouton « Afficher plus » peut disparaître : le focus va à la première ligne ajoutée.
  useEffect(() => {
    if (firstAdded.current === null) return;
    list.current?.children[firstAdded.current]?.querySelector("button")?.focus();
    firstAdded.current = null;
  }, [count]);

  return (
    <>
      <ul ref={list} className="memories__list">
        {shown.map((row) => (
          <MemoryItem
            // Corrigé, un souvenir revient à la lecture.
            key={`${String(row.memory.id)} ${row.memory.updatedAt} ${row.memory.content}`}
            row={row}
            pending={pending}
            onCorrect={onChange}
            onForget={(memory) => {
              onChange(memory, null);
            }}
            onBusy={onBusy}
          />
        ))}
      </ul>
      {shown.length < rows.length ? (
        <button
          type="button"
          className="button button--quiet"
          onClick={() => {
            firstAdded.current = shown.length;
            setCount(shown.length + MEMORIES_PAGE);
          }}
        >
          {t("memories.more")}
        </button>
      ) : null}
    </>
  );
}
