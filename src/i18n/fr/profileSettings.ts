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
  "profileSettings.nav.label": "Sections des réglages",
  "profileSettings.nav.capabilities": "Capacités",
  "profileSettings.nav.folders": "Dossiers",
  "profileSettings.nav.apps": "Applications",
  "profileSettings.nav.control": "Clavier et souris",
  "profileSettings.nav.spentShare": "{percent} %",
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
    "NEXUS fait seul ce qui peut s'annuler ; il demande toujours ton accord pour une action sensible ou critique, et pour toute action qui suit la lecture d'un fichier, une consultation du web ou un regard sur l'écran, jusqu'à une nouvelle conversation.",
  "profileSettings.capabilities.legend": "Ce que NEXUS peut faire",
  "profileSettings.capabilities.memory": "Retenir des souvenirs",
  "profileSettings.capabilities.organization": "Notes, tâches et rappels",
  "profileSettings.capabilities.files": "Lire et ranger des fichiers",
  "profileSettings.capabilities.filesHint":
    "Fichiers : NEXUS lit et range seulement ce qui se trouve dans les dossiers autorisés plus bas. Il demande toujours ton accord pour modifier un fichier ou le mettre à la corbeille, et ne supprime jamais rien pour de bon. Le nom et le contenu de ce qu'il consulte sont envoyés à Anthropic et comptent dans ton budget.",
  "profileSettings.capabilities.applications": "Ouvrir des applications",
  "profileSettings.capabilities.web": "Recherche sur le web",
  "profileSettings.capabilities.webHint":
    "Web : NEXUS cherche et lit des pages. Les mots cherchés, ou l'adresse et ce qu'il veut y trouver, sont envoyés à Anthropic, sans le reste de la conversation. Il ne lit qu'une adresse que tu as écrite ou qu'une recherche a trouvée. Chaque recherche coûte environ un centime, compté dans ton budget ; une page coûte en général moins, un long PDF plus. Si un fichier ou l'écran a été lu dans la conversation, NEXUS te montre les mots ou l'adresse et demande ton accord à chaque fois.",
  "profileSettings.capabilities.screen": "Regarder l'écran",
  "profileSettings.capabilities.screenHint":
    "Regarder l'écran : quand tu le demandes, NEXUS envoie à Anthropic une seule image de l'écran où tu travailles, avec tout ce qui y est affiché, pour environ trois centimes. L'image n'est pas gardée sur le PC, et NEXUS ne touche à rien. Après la lecture d'un fichier ou du web, il demande ton accord avant chaque image.",
  "profileSettings.capabilities.input": "Clavier et souris",
  "profileSettings.capabilities.inputHint":
    "Clavier et souris : quand tu le demandes, NEXUS clique et écrit à ta place dans une application cochée plus bas. « Regarder l'écran » doit être coché aussi. Il demande ton accord pour chaque tâche, puis avant un geste sensible comme envoyer ou supprimer. Des images de cette seule fenêtre sont envoyées à Anthropic ; à 0,50 $ ou 30 actions, il s'arrête et te demande s'il continue. Touche la souris ou le clavier, ou fais Ctrl+Alt+Échap, pour l'arrêter.",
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
  "profileSettings.control.title": "Clavier et souris",
  "profileSettings.control.note":
    "Coche les applications où NEXUS pourra cliquer et écrire pour ce profil. Aucune ne l'est au départ, et rien ne se passe tant que « Clavier et souris » n'est pas coché plus haut. NEXUS écarte ce qu'il reconnaît comme terminal, gestionnaire de mots de passe, jeu ou réglage de Windows, les navigateurs, et les raccourcis avec options. Cette liste peut en oublier : ne coche que ce que tu veux vraiment lui confier.",
  "profileSettings.control.retry": "Relire les applications à autoriser",
  "profileSettings.control.more": "Afficher plus d'applications à autoriser (restantes : {count})",
  "profileSettings.control.search": "Chercher une application à autoriser",
  "profileSettings.control.count": "Applications autorisées : {count}",
  "profileSettings.control.pinLabel": "Ton code PIN, pour changer les applications autorisées",
  "profileSettings.control.save": "Enregistrer les autorisations",
  "profileSettings.control.saved": "Autorisations enregistrées.",
  "profileSettings.folders.title": "Dossiers autorisés",
  "profileSettings.folders.note":
    "Si « Lire et ranger des fichiers » est coché plus haut, NEXUS peut lire les fichiers texte, les PDF et les documents Word de ces dossiers et de leurs sous-dossiers, et y créer, renommer, déplacer, modifier ou mettre à la corbeille des éléments. Il voit le nom de tous les fichiers visibles, mais ne touche pas à ceux dont le nom annonce des mots de passe ou des clés.",
  "profileSettings.folders.loading": "Lecture des dossiers…",
  "profileSettings.folders.retry": "Relire les dossiers",
  "profileSettings.folders.empty": "Aucun dossier autorisé.",
  "profileSettings.folders.missing": "introuvable ou remplacé",
  "profileSettings.folders.remove": "Retirer",
  "profileSettings.folders.removeNamed": "Retirer {path}",
  "profileSettings.folders.pinLabel": "Ton code PIN, pour changer les dossiers",
  "profileSettings.folders.add": "Ajouter un dossier…",
  "profileSettings.folders.pending": "Changement en cours…",
  "profileSettings.folders.added": "Dossier ajouté.",
  "profileSettings.folders.removed": "Dossier retiré.",
  "profileSettings.folders.unchanged": "Aucun dossier choisi.",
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
