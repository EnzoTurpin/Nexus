import { type RefObject, useEffect } from "react";

import { isPinRefusal } from "./pinDraft";

/**
 * Focus après un envoi refusé : le premier champ en erreur quand la saisie est refusée, le champ
 * du PIN vidé quand le cœur le refuse, sinon son message. Seul un nouvel envoi (`attempt`) ou
 * une nouvelle réponse du cœur le déplace : jamais pendant la frappe.
 */
export function useRefusalFocus(
  form: RefObject<HTMLFormElement | null>,
  attempt: number,
  coreError: unknown,
): void {
  useEffect(() => {
    if (attempt === 0) return;
    form.current?.querySelector<HTMLElement>("[aria-invalid='true']")?.focus();
  }, [form, attempt]);

  useEffect(() => {
    if (coreError === null) return;
    const target = isPinRefusal(coreError) ? "input[type='password']" : ".form-error";
    form.current?.querySelector<HTMLElement>(target)?.focus();
  }, [form, coreError]);
}
