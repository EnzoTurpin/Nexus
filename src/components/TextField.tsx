import { type HTMLInputAutoCompleteAttribute, type Ref, useId } from "react";

interface TextFieldProps {
  readonly label: string;
  readonly value: string;
  readonly onChange: (value: string) => void;
  readonly type?: "text" | "password" | "time";
  readonly hint?: string;
  /** Message d'erreur propre au champ ; le rend invalide pour les technologies d'assistance. */
  readonly error?: string | null;
  readonly autoComplete?: HTMLInputAutoCompleteAttribute;
  readonly inputMode?: "text" | "numeric";
  readonly maxLength?: number;
  readonly disabled?: boolean;
  readonly inputRef?: Ref<HTMLInputElement>;
}

/** Champ de saisie avec son libellé, son aide et son erreur, reliés par `aria-describedby`. */
export function TextField({
  label,
  value,
  onChange,
  type = "text",
  hint,
  error = null,
  autoComplete = "off",
  inputMode,
  maxLength,
  disabled = false,
  inputRef,
}: TextFieldProps) {
  const id = useId();
  const hintId = hint === undefined ? undefined : `${id}-hint`;
  const errorId = error === null ? undefined : `${id}-error`;
  const describedBy = [hintId, errorId].filter(Boolean).join(" ") || undefined;

  return (
    <div className="field">
      <label className="field__label" htmlFor={id}>
        {label}
      </label>
      <input
        ref={inputRef}
        id={id}
        className="field__input"
        type={type}
        value={value}
        onChange={(event) => {
          onChange(event.target.value);
        }}
        autoComplete={autoComplete}
        inputMode={inputMode}
        maxLength={maxLength}
        disabled={disabled}
        spellCheck={false}
        aria-invalid={error === null ? undefined : true}
        aria-describedby={describedBy}
      />
      <FieldMessages hint={hint} hintId={hintId} error={error} errorId={errorId} />
    </div>
  );
}

interface FieldMessagesProps {
  readonly hint: string | undefined;
  readonly hintId: string | undefined;
  readonly error: string | null;
  readonly errorId: string | undefined;
}

/** Aide puis erreur d'un champ, reliées au champ par leurs identifiants. */
function FieldMessages({ hint, hintId, error, errorId }: FieldMessagesProps) {
  return (
    <>
      {hint === undefined ? null : (
        <p id={hintId} className="field__hint">
          {hint}
        </p>
      )}
      {error === null ? null : (
        <p id={errorId} className="field__error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}
