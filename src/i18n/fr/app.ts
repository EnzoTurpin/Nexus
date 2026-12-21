/** Textes de la coquille de l'application : démarrage, bandeaux globaux, écrans. */
export const app = {
  "app.header.title": "NEXUS",
  "app.version.loading": "Lecture de la version…",
  "app.version.ready": "Version {version}",
  "app.version.error": "Version indisponible",
  "app.boot.loading": "Démarrage de NEXUS…",
  "app.boot.failed": "NEXUS n'a pas pu démarrer : {reason}",
  "app.boot.retry": "Réessayer",
  "app.shortcut.unavailable":
    "Le raccourci Ctrl+Alt+Échap est pris par une autre application. L'arrêt d'urgence reste disponible dans le menu de l'icône NEXUS.",
  "app.banner.info": "Information :",
  "app.banner.warning": "Attention :",
  "app.banner.dismiss": "Fermer",
  "app.shortcut.unknown":
    "NEXUS n'a pas pu vérifier Ctrl+Alt+Échap : s'il ne répond pas, l'arrêt d'urgence reste dans le menu de l'icône NEXUS.",
  "app.emergency.stopped": "Arrêt d'urgence effectué.",
  "app.emergency.unavailable":
    "L'interface ne reçoit pas les arrêts d'urgence : redémarre NEXUS. Ctrl+Alt+Échap arrête toujours le cœur.",
} as const;
