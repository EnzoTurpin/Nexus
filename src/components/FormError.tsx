import { errorMessage } from "../i18n/errorMessage";

/** Échec d'un envoi au cœur, traduit d'après son code ; rien si `error` est nul. */
export function FormError({ error }: { readonly error: unknown }) {
  if (error === null) return null;
  return (
    <p className="form-error" role="alert" tabIndex={-1}>
      {errorMessage(error)}
    </p>
  );
}
