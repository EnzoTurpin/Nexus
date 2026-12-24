import { type RefObject, useEffect, useRef, useState } from "react";

import { useFocusOnChange } from "../../hooks/useFocusOnChange";
import { t } from "../../i18n/translate";
import type { Memory } from "../../types/Ipc.types";
import { MemoryEditor } from "./MemoryEditor";
import { provenance } from "./memoryView";

interface MemoryItemProps {
  readonly memory: Memory;
  readonly pending: boolean;
  readonly onCorrect: (memory: Memory, content: string) => void;
  readonly onForget: (memory: Memory) => void;
}

type Mode = "reading" | "editing" | "forgetting";

interface ForgetQuestionProps {
  readonly pending: boolean;
  readonly onCancel: () => void;
  readonly onConfirm: () => void;
}

/** Oublier ne s'annule pas : la question se pose avant, « Annuler » d'abord. */
function ForgetQuestion({ pending, onCancel, onConfirm }: ForgetQuestionProps) {
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    cancel.current?.focus();
  }, []);
  return (
    <div className="memory__actions" role="group" aria-label={t("memories.forgetQuestion")}>
      <p className="memory__question">{t("memories.forgetQuestion")}</p>
      <button ref={cancel} type="button" className="button button--quiet" onClick={onCancel}>
        {t("memories.cancel")}
      </button>
      <button
        type="button"
        className="button"
        aria-disabled={pending}
        onClick={() => {
          if (!pending) onConfirm();
        }}
      >
        {t(pending ? "memories.pending" : "memories.forgetConfirm")}
      </button>
    </div>
  );
}

interface MemoryActionsProps {
  readonly text: string;
  readonly editRef: RefObject<HTMLButtonElement | null>;
  readonly onEdit: () => void;
  readonly onForget: () => void;
}

function MemoryActions({ text, editRef, onEdit, onForget }: MemoryActionsProps) {
  return (
    <div className="memory__actions">
      <button
        ref={editRef}
        type="button"
        className="button button--quiet"
        aria-label={t("memories.editNamed", { text })}
        onClick={onEdit}
      >
        {t("memories.edit")}
      </button>
      <button
        type="button"
        className="button button--quiet"
        aria-label={t("memories.forgetNamed", { text })}
        onClick={onForget}
      >
        {t("memories.forget")}
      </button>
    </div>
  );
}

/** Un souvenir, sa provenance, et de quoi le corriger ou l'oublier. */
export function MemoryItem({ memory, pending, onCorrect, onForget }: MemoryItemProps) {
  const [mode, setMode] = useState<Mode>("reading");
  // Au retour, le bouton de départ retrouve le focus.
  const edit = useFocusOnChange<HTMLButtonElement>(mode);
  const text = memory.content;
  const read = () => {
    setMode("reading");
  };

  if (mode === "editing") {
    return (
      <li className="memory">
        <MemoryEditor
          initial={text}
          pending={pending}
          onCancel={read}
          onSave={(content) => {
            onCorrect(memory, content);
          }}
        />
      </li>
    );
  }
  return (
    <li className="memory">
      <p className="memory__text">{text}</p>
      <p className="memory__source">{provenance(memory)}</p>
      {mode === "forgetting" ? (
        <ForgetQuestion
          pending={pending}
          onCancel={read}
          onConfirm={() => {
            onForget(memory);
          }}
        />
      ) : (
        <MemoryActions
          text={text}
          editRef={edit}
          onEdit={() => {
            setMode("editing");
          }}
          onForget={() => {
            setMode("forgetting");
          }}
        />
      )}
    </li>
  );
}
