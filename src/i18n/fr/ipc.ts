/** Messages des codes d'erreur du contrat IPC (`crates/nexus-session/src/ipc/error.rs`). */
export const ipc = {
  "ipc.error.NO_ACTIVE_PROFILE": "Choisis d'abord un profil.",
  "ipc.error.TURN_IN_PROGRESS": "NEXUS répond encore au message précédent.",
  "ipc.error.EMPTY_MESSAGE": "Le message est vide.",
  "ipc.error.MESSAGE_TOO_LONG": "Le message est trop long.",
  "ipc.error.PIN_REJECTED": "Code PIN incorrect.",
  "ipc.error.PIN_LOCKED": "Trop d'essais : réessaie dans {delay}.",
  "ipc.delay.seconds": "{count} s",
  "ipc.delay.minutes": "{count} min",
  "ipc.delay.hours": "{count} h",
  "ipc.error.PIN_LOCKED_NO_DELAY": "Trop d'essais : réessaie dans un moment.",
  "ipc.error.INVALID_PIN_FORMAT": "Le code PIN compte de 4 à 8 chiffres.",
  "ipc.error.CANNOT_RESET_OWN_PIN": "Ton propre code PIN se change dans tes réglages.",
  "ipc.error.NO_PIN_TO_RESET": "Ce profil n'a plus de code PIN.",
  "ipc.error.INVALID_PROFILE_ID": "Identifiant de profil invalide.",
  "ipc.error.INVALID_DISPLAY_NAME":
    "Nom invalide : 1 à 40 caractères, lettres latines (accents compris), chiffres, espace, tiret ou apostrophe.",
  "ipc.error.UNKNOWN_CAPABILITY": "Capacité inconnue.",
  "ipc.error.UNAVAILABLE_CAPABILITY": "Cette capacité n'est pas encore disponible.",
  "ipc.error.INVALID_BUDGET": "Le budget doit être compris entre 0,01 $ et 99 999,99 $.",
  "ipc.error.PROFILE_OPEN":
    "Ce réglage ne se change qu'à l'écran des profils, quand aucun profil n'est ouvert.",
  "ipc.error.UNKNOWN_AUTONOMY": "Niveau d'autonomie inconnu.",
  "ipc.error.PROFILE_NOT_FOUND": "Ce profil n'existe pas.",
  "ipc.error.PROFILE_ALREADY_EXISTS": "Ce profil existe déjà.",
  "ipc.error.DISPLAY_NAME_TAKEN":
    "Un autre profil porte déjà ce nom, ou un nom qui s'écrit presque pareil. Choisis-en un autre.",
  "ipc.error.DATA_TOO_NEW": "Ces données viennent d'une version plus récente de NEXUS.",
  "ipc.error.API_KEY_MISSING":
    "Aucune clé d'API n'est enregistrée : ajoute-la dans « Paramètres », sur l'écran des profils.",
  "ipc.error.INVALID_API_KEY_FORMAT": "Cette clé ne ressemble pas à une clé d'API Anthropic.",
  "ipc.error.CONFIRMATION_UNKNOWN": "Cette demande a expiré ou a déjà reçu une réponse.",
  "ipc.error.BUDGET_EXHAUSTED": "Le budget du mois est épuisé.",
  "ipc.error.INVALID_API_KEY": "La clé d'API est refusée par Anthropic.",
  "ipc.error.CREDIT_EXHAUSTED": "Le crédit du compte Anthropic est épuisé.",
  "ipc.error.RATE_LIMITED": "Trop de requêtes : réessaie dans un instant.",
  "ipc.error.OVERLOADED": "Claude est surchargé : réessaie dans un instant.",
  "ipc.error.NETWORK": "Connexion impossible.",
  "ipc.error.TIMEOUT": "Claude n'a pas répondu à temps.",
  "ipc.error.API_ERROR": "Erreur de l'API ({status}).",
  "ipc.error.API_ERROR_NO_STATUS": "Réponse illisible de l'API.",
  "ipc.error.KEYRING_UNAVAILABLE": "Le Gestionnaire d'identifiants Windows ne répond pas.",
  "ipc.error.UNKNOWN_APPLICATION":
    "Une application de la liste n'est plus proposée par Windows. Relis la liste, puis recommence.",
  "ipc.error.INVALID_SITE":
    "Une ligne n'est pas le nom d'un site, ou la liste dépasse 200 sites. Écris un site par ligne, comme exemple.com.",
  "ipc.error.INVALID_ROUTINE":
    "Cette routine n'est pas valable : vérifie la demande, les jours, l'heure et le plafond.",
  "ipc.error.TOO_MANY_ROUTINES": "Ce profil a déjà 10 routines : supprimes-en une d'abord.",
  "ipc.error.ROUTINE_NOT_DUE": "Cette routine a déjà été faite, ignorée ou suspendue.",
  "ipc.error.INVALID_MEMORY": "Un souvenir tient sur une ligne, en 1 000 caractères au plus.",
  "ipc.error.MEMORY_NOT_FOUND": "Ce souvenir n'existe plus. Relis la liste.",
  "ipc.error.MEMORY_CHANGED": "Ce souvenir a changé entre-temps. Relis la liste.",
  "ipc.error.ROUTINE_NOT_FOUND": "Cette routine n'existe plus.",
  "ipc.error.APPLICATIONS_UNAVAILABLE": "Windows ne donne pas la liste des applications.",
  "ipc.error.FOLDER_REFUSED":
    "NEXUS ne peut pas utiliser ce dossier : choisis plutôt un dossier personnel précis, comme Documents ou Images. Un disque entier, ton dossier utilisateur, un partage réseau et les dossiers de Windows, des programmes ou de configuration sont refusés.",
  "ipc.error.BACKUP_FOLDER_REFUSED":
    "NEXUS ne peut pas sauvegarder ici : choisis une clé USB, un autre disque ou un dossier personnel. Sont refusés un partage réseau, les dossiers de Windows, des programmes ou de NEXUS, et « Sauvegardes NEXUS » : choisis plutôt celui qui le contient.",
  "ipc.error.BACKUP_MISSING":
    "Cette copie n'est plus là. Si elle est sur une clé USB, branche-la, puis recommence.",
  "ipc.error.BACKUP_DAMAGED":
    "Cette copie est abîmée : le profil n'a pas changé. Choisis un autre jour.",
  "ipc.error.PROFILE_DATA_MISSING":
    "Les données de ce profil ont disparu du disque. Remets-les depuis une sauvegarde : « Paramètres », puis « Restaurer un profil ».",
  "ipc.error.FOLDER_ALREADY_ALLOWED":
    "Ce dossier est déjà autorisé, ou se trouve dans un dossier qui l'est.",
  "ipc.error.FOLDER_CHOICE_EXPIRED": "Le choix a pris plus de 5 minutes : recommence.",
  "ipc.error.TOO_MANY_FOLDERS": "Tu as atteint la limite de 20 dossiers : retires-en un d'abord.",
  "ipc.error.FOLDER_UNAVAILABLE": "Windows ne permet pas de lire ce dossier.",
  "ipc.error.UNKNOWN_LINK":
    "NEXUS n'ouvre que les adresses trouvées par une recherche ou lues dans cette conversation. Tu peux copier celle-ci dans ton navigateur si tu la connais.",
  "ipc.error.LINK_UNAVAILABLE": "Windows n'a pas pu ouvrir ton navigateur.",
  "ipc.error.VOICE_DISABLED": "La voix n'est pas activée pour ce profil.",
  "ipc.error.VOICE_NOT_INSTALLED":
    "Les fichiers de la voix manquent ou ont été modifiés : télécharge-les dans tes réglages.",
  "ipc.error.MICROPHONE_UNAVAILABLE":
    "Aucun micro ne répond : vérifie qu'il est branché et choisi dans les paramètres de son de Windows.",
  "ipc.error.MICROPHONE_DENIED":
    "Windows refuse le micro à NEXUS : autorise les applications de bureau dans Paramètres > Confidentialité et sécurité > Microphone.",
  "ipc.error.SPEECH_UNAVAILABLE": "NEXUS n'a pas réussi à comprendre l'enregistrement.",
  "ipc.error.LOUDSPEAKER_UNAVAILABLE":
    "NEXUS ne trouve pas de haut-parleur utilisable : vérifie la sortie du son dans Windows.",
  "ipc.error.READING_FAILED": "NEXUS n'a pas réussi à lire sa réponse à voix haute.",
  "ipc.error.VOICE_DOWNLOAD_FAILED":
    "Le téléchargement de la voix a échoué : vérifie la connexion, puis recommence.",
  "ipc.error.VOICE_DISK_FAILED":
    "Les fichiers de la voix n'ont pas pu être enregistrés : vérifie la place libre sur le disque.",
  "ipc.error.AUTOSTART_UNAVAILABLE":
    "Windows ne permet pas de lire ou de changer le démarrage automatique de NEXUS.",
  "ipc.error.STORAGE": "Erreur d'enregistrement des données.",
  "ipc.error.INTERNAL": "Erreur interne de NEXUS.",
} as const;
