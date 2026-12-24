import { type SubmitEvent, useEffect, useId, useRef, useState } from "react";

import { t } from "../../i18n/translate";
import { MAX_MEMORY_CHARS } from "./memoryView";

interface MemoryEditorProps {
  readonly initial: string;
  readonly pending: boolean;
  readonly onCancel: () => void;
  readonly onSave: (content: string) => void;
}

/** Un souvenir tient sur une ligne : un saut ou une tabulation collés deviennent une espace. */
const oneLine = (text: string) => text.replace(/\s*\p{Cc}+\s*/gu, " ");

const isValid = (text: string) => text !== "" && Array.from(text).length <= MAX_MEMORY_CHARS;

function EditorActions({ pending, onCancel }: Pick<MemoryEditorProps, "pending" | "onCancel">) {
  return (
    <div className="memory__actions">
      <button type="button" className="button button--quiet" onClick={onCancel}>
        {t("memories.cancel")}
      </button>
      <button type="submit" className="button" aria-disabled={pending}>
        {t(pending ? "memories.pending" : "memories.save")}
      </button>
    </div>
  );
}

/** Correction d'un souvenir : une seule ligne de texte, que le champ montre en entier. */
export function MemoryEditor({ initial, pending, onCancel, onSave }: MemoryEditorProps) {
  const [text, setText] = useState(initial);
  const [invalid, setInvalid] = useState(false);
  const field = useRef<HTMLTextAreaElement>(null);
  const id = useId();

  useEffect(() => {
    field.current?.focus();
  }, []);

  const refuse = () => {
    setInvalid(true);
    field.current?.focus();
  };

  const submit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (pending) return;
    const content = text.trim();
    if (!isValid(content)) refuse();
    else if (content === initial) onCancel();
    else onSave(content);
  };

  return (
    <form className="field" onSubmit={submit} noValidate>
      <label className="field__label" htmlFor={id}>
        {t("memories.editLabel")}
      </label>
      <textarea
        ref={field}
        id={id}
        className="field__input memory__field"
        rows={3}
        value={text}
        aria-invalid={invalid ? true : undefined}
        aria-describedby={invalid ? `${id}-error` : undefined}
        onChange={(event) => {
          setText(oneLine(event.target.value));
          setInvalid(false);
        }}
      />
      {invalid ? (
        <p id={`${id}-error`} className="field__error" role="alert">
          {t("memories.editError")}
        </p>
      ) : null}
      <EditorActions pending={pending} onCancel={onCancel} />
    </form>
  );
}
