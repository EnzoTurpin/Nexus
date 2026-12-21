import { useState } from "react";

import { Banner } from "../components/Banner";
import { useEmergencyStop } from "../hooks/useEmergencyStop";
import { t } from "../i18n/translate";
import { useAppContext } from "./AppContext";

/**
 * Bandeaux qui valent pour tous les écrans : raccourci indisponible, écoute impossible, arrêt
 * d'urgence. La confirmation d'arrêt reste jusqu'à ce qu'on la ferme (pas de délai imposé) ;
 * chaque nouvel arrêt la recrée, donc l'annonce de nouveau.
 */
export function GlobalBanners() {
  const { state } = useAppContext();
  const [stops, setStops] = useState(0);
  const [dismissed, setDismissed] = useState(0);
  const listening = useEmergencyStop(() => {
    setStops((count) => count + 1);
  });

  return (
    <header className="shell__banners">
      {state.shortcutRegistered === false ? (
        <Banner tone="warning">{t("app.shortcut.unavailable")}</Banner>
      ) : null}
      {state.shortcutRegistered === null ? (
        <Banner tone="warning">{t("app.shortcut.unknown")}</Banner>
      ) : null}
      {listening === "failed" ? (
        <Banner tone="warning">{t("app.emergency.unavailable")}</Banner>
      ) : null}
      {stops > dismissed ? (
        <Banner
          key={stops}
          tone="info"
          onDismiss={() => {
            setDismissed(stops);
          }}
        >
          {t("app.emergency.stopped")}
        </Banner>
      ) : null}
    </header>
  );
}
