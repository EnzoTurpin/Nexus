import { type RefObject, useEffect, useRef } from "react";

/**
 * Rend le focus à l'élément qui l'avait, ou à l'écran courant si cet élément a disparu ou a été
 * désactivé entre-temps : `focus()` n'a alors aucun effet.
 */
function restoreFocus(previous: Element | null): void {
  if (previous instanceof HTMLElement && previous !== document.body) {
    previous.focus();
    if (document.activeElement === previous) return;
  }
  document.querySelector<HTMLElement>("[data-focus-return]")?.focus();
}

/**
 * Ouvre la boîte en modale au montage, focus sur `initial` ; la referme au démontage en rendant
 * le focus à l'élément qui l'avait. Échap appelle `onEscape` au lieu de fermer la boîte, et
 * `reopen` la rouvre si le navigateur la ferme quand même.
 */
export function useModal(
  dialog: RefObject<HTMLDialogElement | null>,
  initial: RefObject<HTMLButtonElement | null>,
  onEscape: () => void,
) {
  const closing = useRef(false);
  const escape = useRef(onEscape);

  useEffect(() => {
    escape.current = onEscape;
  });

  useEffect(() => {
    const element = dialog.current;
    if (element === null) return;
    const previous = document.activeElement;
    // Le navigateur ne laisse empêcher la fermeture par Échap qu'une fois sans geste entre deux
    // appuis : la touche est arrêtée avant de lui parvenir.
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      escape.current();
    };
    closing.current = false;
    element.addEventListener("keydown", onKeyDown);
    // Modale : le reste de la fenêtre devient inerte tant que la demande est ouverte.
    if (!element.open) element.showModal();
    initial.current?.focus();
    return () => {
      closing.current = true;
      element.removeEventListener("keydown", onKeyDown);
      if (element.open) element.close();
      restoreFocus(previous);
    };
  }, [dialog, initial]);

  const reopen = () => {
    const element = dialog.current;
    if (closing.current || element === null || element.open) return;
    element.showModal();
    initial.current?.focus();
  };

  return { reopen };
}
