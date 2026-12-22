import { type ReactNode, useLayoutEffect, useRef } from "react";

import { t } from "../i18n/translate";

interface BannerProps {
  readonly tone: "info" | "warning";
  readonly children: ReactNode;
  /** Contenu sous la phrase, une liste par exemple. */
  readonly details?: ReactNode;
  /** Affiche un bouton « Fermer » ; sans lui, le bandeau reste tant que sa cause dure. */
  readonly onDismiss?: () => void;
  /** Texte du bouton, à la place de « Fermer ». */
  readonly dismissLabel?: string;
}

/**
 * Bandeau global, dont la phrase est annoncée dès son apparition (`role="alert"` : un `status`
 * inséré après coup est mal lu par plusieurs lecteurs d'écran). La gravité est dite en toutes
 * lettres, pas seulement par la couleur.
 */
export function Banner({ tone, children, details, onDismiss, dismissLabel }: BannerProps) {
  const banner = useRef<HTMLDivElement>(null);

  // Le bouton disparaît avec le bandeau : le focus revient alors à l'écran plutôt qu'à body.
  useLayoutEffect(() => {
    const element = banner.current;
    return () => {
      if (element?.contains(document.activeElement) !== true) return;
      document.querySelector<HTMLElement>("[data-focus-return]")?.focus();
    };
  }, []);

  return (
    <div ref={banner} className={`banner banner--${tone}`}>
      <div>
        <p className="banner__text" role="alert">
          <strong>{t(`app.banner.${tone}`)}</strong> {children}
        </p>
        {details}
      </div>
      {onDismiss === undefined ? null : (
        <button type="button" className="banner__dismiss" onClick={onDismiss}>
          {dismissLabel ?? t("app.banner.dismiss")}
        </button>
      )}
    </div>
  );
}
