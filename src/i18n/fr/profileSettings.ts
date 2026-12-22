/**
 * Réglages du profil ouvert : consommation, autonomie, capacités, budget (ADR-0007, ADR-0012).
 * Les seuils cités suivent le cœur : 80 % (`BUDGET_ALERT_PERCENT`, nexus-core/src/budget.rs) et
 * 40 caractères (`src/features/profiles/displayName.ts`).
 */
export const profileSettings = {
  "profileSettings.view.open": "Réglages",
  "profileSettings.view.back": "Retour à la conversation",
  "profileSettings.view.title": "Réglages de {name}",
  "profileSettings.view.loading": "Chargement des réglages…",
  "profileSettings.view.loadFailed": "Impossible de lire les réglages : {reason}",
  "profileSettings.view.retry": "Réessayer",
  "profileSettings.usage.title": "Consommation",
  "profileSettings.usage.loading": "Lecture de la consommation…",
  "profileSettings.usage.withBudget": "{month} : {spent} dépensés sur un budget de {budget}.",
  "profileSettings.usage.withoutBudget": "{month} : {spent} dépensés, sans budget fixé.",
  "profileSettings.usage.alert": "Plus de 80 % du budget est utilisé.",
  "profileSettings.usage.exhausted":
    "Budget atteint : NEXUS ne répondra plus ce mois-ci, sauf si tu relèves le budget.",
  "profileSettings.usage.note":
    "Coût estimé d'après les tarifs de l'API ; la facture d'Anthropic fait foi.",
  "profileSettings.usage.loadFailed": "Consommation illisible : {reason}",
  "profileSettings.form.title": "Profil",
  "profileSettings.form.nameLabel": "Nom affiché",
  "profileSettings.form.nameError": "Indique un nom de 1 à 40 caractères.",
  "profileSettings.autonomy.legend": "Autonomie",
  "profileSettings.autonomy.cautious": "Prudent",
  "profileSettings.autonomy.cautiousHint":
    "NEXUS demande ton accord avant toute action qui modifie quelque chose.",
  "profileSettings.autonomy.free": "Libre",
  "profileSettings.autonomy.freeHint":
    "NEXUS fait seul ce qui peut s'annuler ; il demande toujours ton accord pour une action sensible ou critique.",
  "profileSettings.capabilities.legend": "Ce que NEXUS peut faire",
  "profileSettings.capabilities.memory": "Retenir des souvenirs",
  "profileSettings.capabilities.organization": "Notes, tâches et rappels",
  "profileSettings.capabilities.files": "Fichiers",
  "profileSettings.capabilities.applications": "Ouvrir des applications",
  "profileSettings.capabilities.web": "Recherche sur le web",
  "profileSettings.capabilities.screen": "Lecture de l'écran",
  "profileSettings.capabilities.input": "Clavier et souris",
  "profileSettings.capabilities.soon": "{label} (bientôt)",
  "profileSettings.apps.title": "Bloquer des applications",
  "profileSettings.apps.note":
    "Si « Ouvrir des applications » est coché plus haut, NEXUS peut ouvrir toutes celles de cette liste. Coche celles qu'il ne doit pas ouvrir pour ce profil. Les invites de commandes, les outils d'administration et les désinstalleurs connus sont exclus.",
  "profileSettings.apps.loading": "Lecture des applications…",
  "profileSettings.apps.retry": "Relire les applications",
  "profileSettings.apps.search": "Chercher une application",
  "profileSettings.apps.count": "Applications bloquées : {count}",
  "profileSettings.apps.found": "Applications trouvées : {count}",
  "profileSettings.apps.missing": "plus proposée sur ce PC",
  "profileSettings.apps.withArguments": "{program}, avec les options du raccourci",
  "profileSettings.apps.more": "Afficher plus (restantes : {count})",
  "profileSettings.apps.pinLabel": "Ton code PIN, pour changer les blocages",
  "profileSettings.apps.save": "Enregistrer les blocages",
  "profileSettings.apps.saved": "Blocages enregistrés.",
  "profileSettings.budget.label": "Budget mensuel en dollars (facultatif)",
  "profileSettings.budget.hint":
    "Laisse vide pour ne pas fixer de budget. NEXUS prévient à 80 % et s'arrête à 100 %.",
  "profileSettings.budget.error":
    "Indique un montant supérieur à 0, avec au plus deux décimales (par exemple 10 ou 12,50).",
  "profileSettings.form.pinLabel": "Ton code PIN, pour enregistrer",
  "profileSettings.form.pinError": "Saisis ton code PIN.",
  "profileSettings.form.save": "Enregistrer les réglages",
  "profileSettings.form.saving": "Enregistrement…",
  "profileSettings.form.saved": "Réglages enregistrés.",
} as const;
