import { type RefObject, useEffect, useRef, useState } from "react";

import { useFocusOnChange } from "../../hooks/useFocusOnChange";
import { t } from "../../i18n/translate";
import type { Memory } from "../../types/Ipc.types";
import { MemoryEditor } from "./MemoryEditor";
import { type MemoryRow, provenance } from "./memoryView";

interface MemoryItemProps {
  readonly row: MemoryRow;
  readonly pending: boolean;
  readonly onCorrect: (memory: Memory, content: string) => void;
  readonly onForget: (memory: Memory) => void;
  /** Le souvenir est en cours de correction ou d'oubli : une recherche ne doit pas l'enlever. */
  readonly onBusy: (id: number, busy: boolean) => void;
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

/** Ce qui réunit les souvenirs qui suivent. */
function RowIntro({ opens }: Pick<MemoryRow, "opens">) {
  if (opens === null) return null;
  return <p className="memory__intro">{t(`memories.${opens}`)}</p>;
}

/** Signale le souvenir tant que la personne y travaille. */
function useBusyMark(id: number, busy: boolean, onBusy: MemoryItemProps["onBusy"]) {
  useEffect(() => {
    if (!busy) return;
    onBusy(id, true);
    return () => {
      onBusy(id, false);
    };
  }, [id, busy, onBusy]);
}

/** Un souvenir, sa provenance, et de quoi le corriger ou l'oublier. */
export function MemoryItem({ row, pending, onCorrect, onForget, onBusy }: MemoryItemProps) {
  const { memory, similar, opens } = row;
  const { id, content: text } = memory;
  const [mode, setMode] = useState<Mode>("reading");
  // Au retour, le bouton de départ retrouve le focus.
  const edit = useFocusOnChange<HTMLButtonElement>(mode);
  const goTo = (next: Mode) => () => {
    setMode(next);
  };

  useBusyMark(id, mode !== "reading", onBusy);

  return (
    <li className={similar ? "memory memory--similar" : "memory"}>
      <RowIntro opens={opens} />
      {mode === "editing" ? (
        <MemoryEditor
          initial={text}
          pending={pending}
          onCancel={goTo("reading")}
          onSave={(content) => {
            onCorrect(memory, content);
          }}
        />
      ) : (
        <>
          <p className="memory__text">{text}</p>
          <p className="memory__source">{provenance(memory)}</p>
        </>
      )}
      {mode === "forgetting" ? (
        <ForgetQuestion
          pending={pending}
          onCancel={goTo("reading")}
          onConfirm={() => {
            onForget(memory);
          }}
        />
      ) : null}
      {mode === "reading" ? (
        <MemoryActions
          text={text}
          editRef={edit}
          onEdit={goTo("editing")}
          onForget={goTo("forgetting")}
        />
      ) : null}
    </li>
  );
}
