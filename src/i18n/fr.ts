import { app } from "./fr/app";
import { confirmation } from "./fr/confirmation";
import { conversation } from "./fr/conversation";
import { core } from "./fr/core";
import { day } from "./fr/day";
import { ipc } from "./fr/ipc";
import { main } from "./fr/main";
import { memories } from "./fr/memories";
import { onboarding } from "./fr/onboarding";
import { pinSettings } from "./fr/pinSettings";
import { profileSettings } from "./fr/profileSettings";
import { profiles } from "./fr/profiles";
import { routines } from "./fr/routines";
import { settings } from "./fr/settings";
import { tools } from "./fr/tools";
import { voice } from "./fr/voice";

/**
 * Textes de l'interface, regroupés par module dans `src/i18n/fr/`. Le français est la langue de
 * référence (addendum Rust de CLAUDE.md).
 * Version 40 du 2026-12-24 : écran des souvenirs.
 * Version 39 du 2026-12-24 : plan d'une demande en plusieurs étapes.
 * Version 38 du 2026-12-24 : routines.
 * Version 37 du 2026-12-24 : sauvegardes et restauration d'un profil.
 * Version 36 du 2026-12-24 : début d'une nouvelle conversation, attentes en minutes ou en heures.
 * Version 35 du 2026-12-24 : ce qui change dans une demande d'accord.
 * Version 34 du 2026-12-24 : message non envoyé.
 * Version 33 du 2026-12-24 : sites interdits au clavier et à la souris, accord pour un site.
 * Version 32 du 2026-12-24 : tâches au clavier et à la souris.
 * Version 31 du 2026-12-24 : applications où NEXUS peut agir.
 * Version 30 du 2026-12-24 : prix mesuré d'un regard sur l'écran.
 * Version 29 du 2026-12-23 : regarder l'écran.
 * Version 28 du 2026-12-23 : appel « Nexus » à la voix.
 * Version 27 du 2026-12-23 : noyau de l'interface, repères du jour.
 * Version 26 du 2026-12-23 : NEXUS répond à voix haute.
 * Version 25 du 2026-12-23 : parler à NEXUS.
 * Version 24 du 2026-12-23 : lire une page web.
 * Version 23 du 2026-12-23 : chercher sur le web, ouvrir les adresses trouvées.
 * Version 22 du 2026-12-23 : prudence gardée jusqu'à une nouvelle conversation.
 * Version 21 du 2026-12-22 : lire des PDF et des documents Word.
 * Version 20 du 2026-12-22 : ranger des fichiers.
 * Version 19 du 2026-12-22 : lire des fichiers.
 * Version 18 du 2026-12-22 : dossiers autorisés.
 * Version 17 du 2026-12-22 : ouvrir des applications, liste de blocage.
 * Version 16 du 2026-12-22 : applications autorisées.
 * Version 15 du 2026-12-22 : rappels manqués.
 * Version 14 du 2026-12-21 : démarrage avec Windows.
 * Version 13 du 2026-12-21 : outils des rappels.
 * Version 12 du 2026-12-21 : outils des tâches.
 * Version 11 du 2026-12-21 : outils des notes.
 */
export const fr = {
  ...app,
  ...onboarding,
  ...profiles,
  ...settings,
  ...main,
  ...profileSettings,
  ...pinSettings,
  ...conversation,
  ...confirmation,
  ...core,
  ...day,
  ...memories,
  ...routines,
  ...tools,
  ...voice,
  ...ipc,
} as const;

export type TranslationKey = keyof typeof fr;
