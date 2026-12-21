import { FormError } from "../../components/FormError";

interface PinFormFooterProps {
  /** Refus du cœur, traduit d'après son code. */
  readonly error: unknown;
  /** Un envoi du PIN est en cours dans la section : le bouton reste focalisable mais inactif. */
  readonly busy: boolean;
  readonly label: string;
  /** Action secondaire ou destructive, moins mise en avant. */
  readonly quiet?: boolean;
}

/** Refus du cœur puis bouton d'envoi, communs aux formulaires du PIN. */
export function PinFormFooter({ error, busy, label, quiet = false }: PinFormFooterProps) {
  return (
    <>
      <FormError error={error} />
      <div className="form-actions">
        <button
          type="submit"
          className={quiet ? "button button--quiet" : "button"}
          aria-disabled={busy}
        >
          {label}
        </button>
      </div>
    </>
  );
}
