import { LOCALE } from "../../i18n/locale";
import type { Application } from "../../types/Ipc.types";

/** Applications montrées d'un coup ; le bouton « Afficher plus » en ajoute autant. */
export const APPS_PAGE = 50;

/** Limite du cœur (`MAX_ALLOWED_APPS`), signalée ici avant l'envoi. */
export const MAX_ALLOWED_APPS = 100;

const DIACRITICS = /\p{Diacritic}/gu;

function plain(text: string): string {
  return text.normalize("NFD").replace(DIACRITICS, "").toLowerCase();
}

/** Autorisées d'abord, puis par nom : le profil retrouve ses choix sans chercher. */
export function sortApps(apps: readonly Application[]): readonly Application[] {
  return [...apps].sort(
    (a, b) => Number(b.allowed) - Number(a.allowed) || a.name.localeCompare(b.name, LOCALE),
  );
}

/** Applications dont le nom contient `query`, sans tenir compte des accents ni de la casse. */
export function searchApps(apps: readonly Application[], query: string): readonly Application[] {
  const wanted = plain(query.trim());
  return apps.filter((app) => plain(app.name).includes(wanted));
}
