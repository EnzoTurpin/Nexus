import { type RefObject, useEffect, useRef } from "react";

/**
 * Place le focus sur l'élément rendu quand `key` change (nouvel écran), pour qu'il ne tombe pas
 * sur `body` quand le bouton qui l'avait disparaît (WCAG 2.4.3). Pas au premier rendu : le
 * focus de départ reste celui du navigateur.
 */
export function useFocusOnChange<T extends HTMLElement>(key: string): RefObject<T | null> {
  const element = useRef<T>(null);
  const previous = useRef(key);

  useEffect(() => {
    if (previous.current === key) return;
    previous.current = key;
    element.current?.focus();
  }, [key]);

  return element;
}
