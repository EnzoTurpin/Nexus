/** Paramètres généraux, ouverts depuis le choix du profil (amendement de l'ADR-0014). */
export const settings = {
  "settings.general.title": "Paramètres",
  "settings.general.intro": "Ces réglages valent pour tous les profils et s'ouvrent sans code PIN.",
  "settings.general.back": "Retour aux profils",
  "settings.autostart.title": "Démarrage",
  "settings.autostart.label": "Lancer NEXUS avec Windows",
  "settings.autostart.hint":
    "NEXUS démarre sans ouvrir sa fenêtre, dans la zone de notification. Sans lui, les rappels ne sonnent pas.",
  "settings.autostart.unavailable": "Ce réglage n'existe que dans la version installée de NEXUS.",
  "settings.apiKey.title": "Clé d'API Anthropic",
  "settings.apiKey.configured":
    "Une clé est rangée dans le Gestionnaire d'identifiants Windows. Elle n'est jamais réaffichée.",
  "settings.apiKey.missing": "Aucune clé enregistrée : NEXUS ne peut pas parler à Claude.",
  "settings.apiKey.label": "Clé d'API",
  "settings.apiKey.replaceLabel": "Nouvelle clé d'API",
  "settings.apiKey.hint": "Elle commence par sk-ant-. Tu la trouves dans la console Anthropic.",
  "settings.apiKey.save": "Enregistrer la clé",
  "settings.apiKey.replace": "Remplacer la clé",
  "settings.apiKey.saving": "Enregistrement…",
  "settings.apiKey.saved": "Clé enregistrée.",
  "settings.apiKey.delete": "Supprimer la clé",
  "settings.apiKey.deleteQuestion":
    "Supprimer la clé ? Aucun profil ne pourra plus parler à Claude avant l'enregistrement d'une nouvelle clé.",
  "settings.apiKey.deleteCancel": "Annuler",
  "settings.apiKey.deleteConfirm": "Supprimer",
  "settings.apiKey.deleting": "Suppression…",
  "settings.apiKey.deleted": "Clé supprimée.",
} as const;
