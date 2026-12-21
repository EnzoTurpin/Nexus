import type { ReactNode } from "react";

import { t } from "../i18n/translate";

interface BannerProps {
  readonly tone: "info" | "warning";
  readonly children: ReactNode;
  /** Affiche un bouton « Fermer » ; sans lui, le bandeau reste tant que sa cause dure. */
  readonly onDismiss?: () => void;
}

/**
 * Bandeau global, annoncé dès son apparition (`role="alert"` : un `status` inséré après coup
 * est mal lu par plusieurs lecteurs d'écran). La gravité est dite en toutes lettres, pas
 * seulement par la couleur.
 */
export function Banner({ tone, children, onDismiss }: BannerProps) {
  return (
    <div className={`banner banner--${tone}`} role="alert">
      <p className="banner__text">
        <strong>{t(`app.banner.${tone}`)}</strong> {children}
      </p>
      {onDismiss === undefined ? null : (
        <button
          type="button"
          className="banner__dismiss"
          onClick={() => {
            // Le bouton disparaît avec le bandeau : le focus revient à l'écran plutôt qu'à body.
            document.querySelector<HTMLElement>("[data-focus-return]")?.focus();
            onDismiss();
          }}
        >
          {t("app.banner.dismiss")}
        </button>
      )}
    </div>
  );
}
