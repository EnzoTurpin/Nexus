# Changelog

Les évolutions notables de NEXUS sont consignées ici, au format
[Keep a Changelog](https://keepachangelog.com/fr/1.1.0/). Les versions suivent
[SemVer](https://semver.org/lang/fr/).

## [Unreleased]

### Added
- Paramètres accessibles avant le premier profil, pour poser la clé d'API ou restaurer une sauvegarde.
- Souvenirs : les réglages montrent ce que NEXUS retient, avec sa provenance. Chaque souvenir se corrige ou
  s'oublie, et ceux qui se ressemblent sont réunis. La base du profil passe en version 15.
- Tâches en plusieurs étapes : NEXUS montre son plan et l'état de chaque étape. Il peut enchaîner
  jusqu'à 30 séries d'actions, et rend la main après 0,50 $.
- Routines : NEXUS fait une demande tout seul aux jours et à l'heure choisis dans les réglages, si le
  profil est ouvert, puis range la réponse dans la conversation et prévient. Chaque routine a son
  plafond de dépense. Une routine manquée se lance ou s'ignore à l'ouverture du profil.
- Sauvegardes : NEXUS copie chaque jour tous les profils et garde les 7 dernières copies, sur le PC et, si
  tu le choisis dans les paramètres, sur une clé USB ou un autre disque. Un profil se restaure depuis
  l'une d'elles, avec son code PIN.
- Mise à jour plus sûre : avant de changer le format d'une base, NEXUS en garde une copie à côté,
  effacée après sept jours.
- Demande d'accord : quand NEXUS modifie un texte, ce qui change est surligné dans l'ancien et le
  nouveau, et les boutons restent visibles même si les deux sont longs.
- Message non envoyé : quand NEXUS refuse un message avant de l'enregistrer (budget épuisé, clé
  absente…), la conversation le dit sous ce message.
- Réglages gardés : une demande d'accord qui ramène à la conversation ne fait plus perdre les
  changements en cours dans les réglages. Les codes PIN tapés, eux, sont effacés.
- Notes : NEXUS écrit, lit, cherche (accents ignorés), modifie et supprime les notes du profil, sous
  la capacité « Notes, tâches et rappels ». Modifier demande toujours une confirmation, supprimer
  aussi ; écrire une note est autorisé en mode Libre.
- Tâches : NEXUS ajoute des tâches avec une échéance facultative (un jour, sans heure), les liste
  par échéance, les marque faites ou de nouveau à faire, les modifie et les supprime. Modifier et
  supprimer demandent toujours une confirmation.
- Rappels : NEXUS programme un rappel à une heure de Paris (dans les deux ans, 100 en attente
  au plus), liste les rappels en attente et en annule un après confirmation.
- Notifications Windows des rappels, même quand le profil est verrouillé : le texte du rappel si
  son profil est ouvert, « Rappel pour <nom> » sinon. Un rappel en retard de plus de cinq minutes
  (application éteinte) est manqué. Les notifications d'un profil sont effacées de Windows
  quand il se verrouille. Programmer un rappel demande toujours confirmation. Nouvelle
  dépendance : la crate `windows` (notifications WinRT), appelée seulement depuis Rust.
- Démarrage avec Windows : NEXUS installé se lance avec la session, sans ouvrir sa fenêtre, dans la
  zone de notification. Activé d'office au premier lancement, il se règle dans les paramètres
  généraux ou le Gestionnaire des tâches. Nouvelle dépendance : la crate `auto-launch`.
- Rappels manqués : une seule notification par profil en donne le nombre, sans texte, et une
  bannière les liste avec leur heure à l'ouverture du profil, jusqu'au bouton « J'ai vu ».
- Ouvrir des applications : NEXUS lance à la demande les applications et les jeux du menu Démarrer,
  avec confirmation en mode Prudent. Les invites de commandes, les outils d'administration et les
  désinstalleurs sont exclus ; chaque profil peut en bloquer d'autres dans ses réglages. Les
  nouveaux profils ont cette capacité d'office ; un profil existant l'active dans ses réglages.
- Les nouveaux profils reçoivent la capacité « Notes, tâches et rappels » avec la mémoire ; un profil
  existant la coche dans ses réglages.
- Dossiers autorisés : chaque profil choisit dans ses réglages, avec la fenêtre de Windows et PIN
  redemandé, les dossiers où NEXUS peut lire des fichiers. Aucun au départ. La base du profil passe en version 8. Nouvelle dépendance :
  `tauri-plugin-dialog`, appelée seulement depuis Rust.
- Lire des fichiers : NEXUS liste un dossier autorisé, cherche un fichier par son nom et lit les
  fichiers texte, sans rien modifier. Un fichier dont le nom annonce des mots de passe ou des clés n'est
  jamais ouvert.
  La capacité est décochée au départ : le contenu lu est envoyé à Anthropic. Après une lecture, toute
  action demande un accord jusqu'à une nouvelle conversation, même en mode Libre. La base du profil
  passe en version 9.
- Ranger des fichiers : dans les dossiers autorisés, NEXUS crée des dossiers et des fichiers texte,
  renomme, déplace, modifie un texte et met à la corbeille. Modifier et mettre à la corbeille
  demandent toujours une confirmation, avec le chemin complet. Rien n'est jamais écrasé ni supprimé
  pour de bon, et aucun programme ni script n'est créé.
- Lire des PDF et des documents Word (`.docx`) : NEXUS en lit le texte, sans les images, jusqu'à 20 Mo.
  Un document protégé par un mot de passe ou fait de pages scannées est signalé. La lecture se fait
  dans un processus à part, limité en mémoire et en durée. Nouvelles dépendances : `hayro-interpret`,
  `zip` et `quick-xml`.
- Chercher sur le web : NEXUS cherche, résume les résultats et cite ses sources, dont les adresses
  s'ouvrent d'un clic dans le navigateur. La recherche ne contient que les mots cherchés, jamais la
  conversation. Elle coûte environ un centime, compté dans le budget du profil, 5 fois au plus par
  message. Si un fichier ou l'écran a été lu dans la conversation, chaque recherche montre ses mots et demande un
  accord. Après une recherche, toute action qui change quelque chose demande un accord jusqu'à une nouvelle conversation. La
  capacité est décochée au départ. La base du profil passe en version 10.
- Lire une page web : NEXUS ouvre une adresse que tu as écrite, ou qu'une recherche a trouvée, page ou PDF,
  et répond d'après son contenu. Après la lecture d'un fichier ou de l'écran, il montre l'adresse et demande un accord.
- NEXUS dit qu'une application est bloquée par le profil, au lieu de la dire introuvable.
- Parler à NEXUS : maintiens le bouton « Parler » ou Ctrl+Alt+N, parle, et le texte reconnu part comme un
  message écrit. La reconnaissance se fait sur le PC ; le son n'est ni enregistré ni envoyé. Un témoin
  montre quand le micro est ouvert. La voix est coupée au départ : chaque profil l'active dans ses
  réglages, PIN redemandé, et télécharge une fois 672 Mo. Nouvelles dépendances : `sherpa-onnx`, `cpal` et `reqwest`.
- NEXUS répond à voix haute à un message dicté, phrase par phrase, sans lire les liens, le code ni les
  tableaux. Le bouton « Silence » l'interrompt, comme lui parler, verrouiller le profil ou lancer l'arrêt
  d'urgence. Chaque profil choisit parmi dix voix ou coupe la lecture dans ses réglages. La voix est
  fabriquée sur le PC ; 145 Mo de plus à télécharger une fois.
- Appeler NEXUS par son nom : « Nexus, quelle heure est-il ? », sans toucher au PC, même fenêtre fermée.
  Coupé au départ, il s'active dans les réglages de la voix, PIN redemandé. Le micro reste alors ouvert, ce
  que montre un point ambre sur l'icône près de l'horloge ; son menu permet de le fermer. Les phrases qui ne
  commencent pas par « Nexus » sont oubliées sur le PC. Le registre des profils passe en version 7.
- Regarder l'écran : à la demande (« c'est quoi cette erreur ? »), NEXUS prend une seule image de l'écran
  où l'on travaille, sans sa propre fenêtre, l'envoie à Anthropic et répond. L'image n'est gardée nulle
  part sur le PC. Après un regard, agir ou chercher sur le web demande un accord. La capacité est décochée au
  départ ; un regard coûte environ trois centimes, comptés dans le budget. La base du profil passe en
  version 11. Nouvelle dépendance directe : la crate `png`.
- Réglages « Clavier et souris » : chaque profil choisit, PIN redemandé, les applications où NEXUS pourra cliquer
  et écrire. Aucune au départ. La base du profil passe
  en version 12.
- Clavier et souris : à la demande, NEXUS mène une tâche dans la fenêtre d'une application cochée. Il demande un
  accord pour la tâche, même en mode Libre, puis pour chaque geste sensible (envoyer, supprimer, payer,
  enregistrer). Toucher la souris ou le clavier, ou Ctrl+Alt+Échap, l'arrête. À 0,50 $ ou 30 actions, une
  notification et une boîte demandent s'il continue. Il n'écrit jamais dans un champ de mot de passe et n'utilise
  pas le presse-papiers. Les images de la fenêtre ne sont gardées nulle part. La capacité est décochée au
  départ et demande aussi « Regarder l'écran ».
- Clavier et souris dans Chrome et Edge : NEXUS lit l'adresse de la page avant chaque image et chaque geste, et
  demande un accord pour chaque nouveau site. Les banques et sites de paiement qu'il connaît sont toujours
  refusés, comme les boutons qui paient ; « Sites interdits », dans les réglages, en ajoute d'autres, PIN
  redemandé. Hors de la page, il n'utilise que la barre d'adresse, Précédent, Suivant et Recharger. La base du
  profil passe en version 13.

### Changed
- Nouvel habillage de l'interface, dans l'esprit de JARVIS : fond presque noir, lumière cyan, ambre pour
  ce qui demande ton attention, rouge pour une action critique. Une seule police, Saira Semi
  Condensed, embarquée, remplace Space Grotesk et Inter.
- Conversation : un noyau animé montre si NEXUS t'écoute, réfléchit, répond, te parle ou attend ton accord. L'écran occupe
  toute la fenêtre, et seule la liste des messages défile. Les anneaux restent immobiles si Windows
  demande de réduire les animations.
- Repères du jour autour du noyau : le prochain rappel, les tâches à faire et la dépense du mois. Le
  texte du rappel reste visible tant que le profil est ouvert.
- Réponses mises en forme : gras, italique, titres, listes et code s'affichent au lieu de leurs signes
  Markdown.
- NEXUS parle un quart plus vite.
- Demande d'accord : le délai restant se lit aussi sur un anneau du noyau. L'arrêt d'urgence
  s'affiche dans une boîte rouge à fermer, à la place d'un bandeau.
- Choix du profil : un anneau autour des initiales se remplit à chaque chiffre du PIN, sans jamais
  montrer lequel.
- Réglages du profil : une navigation mène à chaque section, le long d'un noyau qui montre la part du
  budget déjà dépensée.
- L'index de recherche de la mémoire efface lui aussi les textes oubliés ou modifiés.
- La base d'un profil passe en version 7 et le registre des profils en version 6 : ils ne
  s'ouvrent plus avec NEXUS 0.1.0.

### Fixed
- Appel « Nexus » : une demande dite après une courte pause n'est plus perdue.
- Clé d'API : si Windows ne répond pas, l'écran des profils se débloque au bout de dix secondes.
- Réglages : la consommation se met à jour tant qu'ils sont ouverts, et le code PIN est demandé même si
  l'interface croyait le profil sans code.

## [0.1.0] - 2026-12-21

### Added
- Fenêtre principale qui affiche la version de NEXUS, lue auprès du cœur Rust.
- Icône dans la zone de notification, avec les actions « Ouvrir NEXUS » et « Quitter ». Fermer la
  fenêtre la masque sans quitter l'application.
- Instance unique : relancer NEXUS ramène la fenêtre existante au premier plan.
- Journaux quotidiens dans le dossier de l'application, conservés 14 jours.
- Installateur NSIS pour l'utilisateur courant, en français.
- Journal d'audit relisible, du plus récent au plus ancien, avec l'identifiant de chaque appel
  d'outil.
- Stockage local, pas encore relié à l'interface : registre des profils avec PIN haché
  (Argon2id) et verrouillage après des erreurs répétées ; une base SQLite par profil avec
  historique des conversations en ajout seul, compaction, mémoire à long terme cherchable sans
  accents, journal d'audit et suivi de la consommation.
- Cœur de l'agent, pas encore relié à l'interface : conversation en continu avec Claude Opus 5.5,
  annulable, avec repli automatique vers un autre modèle en cas de refus ; historique en ajout
  seul, avec la date et l'heure de Paris à chaque message ; coût de chaque requête au tarif du
  modèle qui l'a servie, estimé pour une réponse interrompue, et budget mensuel vérifié avant
  chaque envoi. Une conversation que Claude refuse est archivée, et la suivante repart de zéro.
- Outils de l'agent, pas encore reliés à l'interface : Claude peut chercher, retenir, modifier
  et oublier des souvenirs dans la mémoire à long terme du profil. Chaque appel suit la politique
  de sécurité, demande une confirmation quand elle est exigée et est consigné dans le journal
  d'audit. Un tour compte au plus 10 séries d'appels d'outil, et le budget est revérifié avant
  chaque requête.
- Compaction des longues conversations, pas encore reliée à l'interface : au-delà de 200 000
  jetons, Claude résume la conversation après sa réponse et garde les deux derniers échanges mot
  pour mot. Après une mise à jour de NEXUS ou de ses outils, la conversation ouverte est résumée
  puis continue avec la nouvelle configuration : les conversations ouvertes avant la version
  précédente reçoivent ainsi leurs outils. Chaque résumé est compté dans le budget. Après un
  résumé échoué, NEXUS attend que la conversation ait grossi avant de réessayer ; après trois
  échecs de suite, elle est archivée et la suite repart d'une conversation neuve.
- Règles du cœur, pas encore reliées à l'interface : décision d'exécuter, de confirmer ou de
  refuser une action selon son risque, l'autonomie du profil et ses capacités consenties ; profils
  et leur identifiant ; verrouillage après des erreurs de PIN ; budget mensuel par profil.

- Session du profil actif et contrat IPC, pas encore reliés à des écrans : 17 commandes pour
  les profils, le PIN, les réglages, l'envoi d'un message en continu, l'annulation, les
  confirmations et la clé d'API. Le PIN est redemandé pour les réglages et la
  réinitialisation du PIN de l'autre profil ; on ne réinitialise jamais son propre PIN.
- Clé d'API rangée dans le Gestionnaire d'identifiants Windows, commune aux profils.

- Arrêt d'urgence sur Ctrl+Alt+Échap, où que soit le focus, et dans le menu de l'icône de
  notification : il annule le tour en cours, ses confirmations et une compaction en cours.
- Interface : au démarrage, NEXUS choisit son écran selon la clé d'API et les profils, prévient
  quand une autre application a pris Ctrl+Alt+Échap, et confirme chaque arrêt d'urgence par un
  bandeau qui reste jusqu'à ce qu'on le ferme.
- Premier lancement : saisie de la clé d'API, que l'on peut remettre à plus tard, puis création
  du premier profil. Écran des profils : choix d'un profil, déverrouillage par PIN avec le délai
  d'attente affiché après trop d'essais, création d'un autre profil avec un PIN facultatif. Au
  déverrouillage, NEXUS montre la dernière réinitialisation du PIN par un autre profil et le
  nombre total. Polices Space Grotesk et Inter embarquées, sans appel réseau.
- Au déverrouillage, l'écran principal reprend la conversation ouverte : ses 200 derniers
  messages, en texte brut, avec l'heure de Paris, le plus récent en bas. Un message de plus de
  8 000 caractères est coupé, et l'écran le signale.
- Conversation avec NEXUS dans l'écran principal : Entrée envoie, Maj+Entrée va à la ligne ; la
  réponse s'affiche au fil de l'écriture, avec ce que fait NEXUS (réflexion, souvenirs, résumé)
  et un bouton « Arrêter ». Avis sous la conversation : budget bientôt atteint, réponse coupée,
  limite d'actions, conversation recommencée, refus de Claude. Bouton « Nouvelle conversation ».
- Boîte de confirmation quand NEXUS veut agir : action, niveau de risque, texte concerné (le
  texte remplacé à part du nouveau) et délai avant refus automatique. Le focus est sur
  « Refuser » ; Échap refuse et la boîte reste ouverte jusqu'à la fin de la demande.
- Menu « Paramètres » en bas de l'écran des profils, ouvert sans profil ni PIN : il dit si une
  clé d'API est enregistrée, sans jamais l'afficher, et permet de l'enregistrer, de la remplacer
  ou de la supprimer après confirmation.
- Réglages du profil ouvert, depuis le bouton « Réglages » de l'écran principal : dépense du mois
  face au budget, avec un avertissement écrit à 80 % puis au budget atteint ; nom affiché,
  autonomie Prudent ou Libre avec ce que chacune permet, capacités (celles qui n'ont pas encore
  d'outil sont grisées « bientôt ») et budget mensuel en dollars. Le PIN du profil est redemandé
  pour enregistrer. Une réponse en cours continue sous les réglages, et une demande de
  confirmation ramène à la conversation.
- Code PIN dans les réglages du profil : le poser, le changer (l'actuel est redemandé, le
  nouveau saisi deux fois) ou le retirer avec le PIN actuel. Un profil peut aussi retirer le PIN
  oublié d'un autre profil, en redonnant le sien s'il en a un, ou en cochant une confirmation qui
  le nomme ; l'autre profil en est prévenu à sa prochaine ouverture.

### Fixed
- Une conversation qui repart de zéro montre où elle commence ; « Retour aux profils » attend la fin
  d'un enregistrement ; un seul profil s'ouvre à la fois ; un blocage du code PIN s'affiche en minutes.
- Les réponses de NEXUS affichent leur heure dès la fin du tour, comme les messages envoyés.
- NEXUS tutoie toujours la personne qui lui parle, au lieu de passer parfois au vouvoiement.
- NEXUS retente de prendre Ctrl+Alt+Échap à chaque déverrouillage quand une autre application
  le tenait au démarrage, et met alors à jour le menu de l'icône.

### Changed
- La clé d'API se pose, se change et se supprime sans profil ni PIN, dans les paramètres
  généraux de l'écran des profils (amendement de l'ADR-0014).
- Les réglages du profil (budget, autonomie, capacités) s'appliquent dès la requête ou l'appel
  d'outil suivant, même au milieu d'une réponse, et non plus au message suivant. Une capacité
  retirée pendant une demande de confirmation l'emporte sur l'approbation.
- La demande de confirmation d'un outil sépare l'action, donnée par une clé que l'interface
  traduit, du texte concerné.

### Fixed
- Un outil dont la transaction est annulée par le stockage (disque plein) est consigné « échoué »
  dans le journal d'audit, et non plus « non exécuté ».
- L'archivage d'un historique illisible est signalé à l'interface, au lieu de faire disparaître
  la conversation sans explication.
- Le journal indique l'emplacement et la raison de chaque bloc de réflexion que l'API écarte, et
  plus seulement leur nombre.
- Un message envoyé après une réponse interrompue n'est plus refusé par l'API : la fin de
  l'historique est réparée avant chaque tour.
- Un historique illisible n'empêche plus d'écrire : la conversation est archivée et le message
  part dans une nouvelle.
- Une erreur interne au milieu d'une série d'appels d'outil ne fait plus perdre les résultats déjà
  obtenus, et un arrêt d'urgence pendant le dernier appel annule le tour avant toute nouvelle
  requête.
- Un appel d'outil coupé par la longueur maximale de la réponse est enregistré avec une entrée
  vide, que l'API accepte de relire.
- Le journal d'audit refusait une confirmation annulée sans réponse, et acceptait à tort une
  action confirmée sans réponse de l'utilisateur.
- L'avertissement d'un PIN réinitialisé nomme la réinitialisation la plus récente, et non plus
  la plus ancienne.
- L'écran d'un profil ouvert garde la même largeur quel que soit son contenu, ses textes sont
  alignés à gauche comme ses champs, et le champ de message ne déborde plus.
- Un message envoyé sans clé d'API dit où l'enregistrer.

### Security
- Le cœur refuse de changer ou de supprimer la clé d'API tant qu'un profil est ouvert
  (`PROFILE_OPEN`), et plus seulement l'interface : la clé ne change jamais pendant une session
  ouverte.
- Le cœur refuse de consentir une capacité qu'aucun outil n'exerce encore
  (`UNAVAILABLE_CAPABILITY`) ; une capacité déjà consentie peut rester ou être retirée.
- Le budget mensuel est borné par le cœur entre 0,01 $ et 99 999,99 $ (`INVALID_BUDGET`) ;
  « sans plafond » reste possible.
- Les champs de la clé d'API et du PIN n'ont plus le bouton de WebView2 qui montrait la saisie en
  clair.
- Un nouveau profil ne reçoit plus que la capacité « Retenir des souvenirs », la seule qui ait un
  outil ; les autres se demanderont avec leur outil.
- Le cœur refuse de réinitialiser le PIN d'un profil qui n'en a pas : de fausses traces ne
  peuvent plus noyer la vraie dans l'avertissement montré à ce profil.
- Les noms de profil n'acceptent plus que l'alphabet latin, les chiffres, l'espace, le tiret et
  l'apostrophe, et deux profils ne peuvent plus porter des noms qui se lisent pareil (casse,
  accents, espaces, I/l/1 et O/0 près) : un profil ne peut plus en imiter un autre sur l'écran de
  choix ni signer une réinitialisation de PIN du nom d'un autre.
- Le texte cité dans une demande de confirmation est vérifié par le cœur avant l'affichage :
  caractères invisibles, de contrôle ou d'inversion du sens d'écriture marqués ; au-delà de
  2 000 caractères, la demande est refusée sans être posée. « Autoriser » n'accepte un clic
  qu'après un court délai, pour qu'un clic lancé avant l'ouverture de la boîte ne l'approuve
  pas.
- Une demande de confirmation porte un identifiant à usage unique et vaut refus sans réponse
  au bout de 2 minutes. Aucune commande ne renvoie la clé d'API, et l'interface ne reçoit
  qu'un code d'erreur, jamais le texte d'une erreur interne.
- Une capacité retirée pendant une demande de confirmation l'emporte sur l'approbation, et un
  agent dont la session est fermée ne permet plus aucune action.
- Un appel d'outil arrêté juste après son approbation, ou interrompu par une erreur du stockage,
  n'est consigné qu'une fois dans le journal d'audit, avec la réponse de l'utilisateur.
- La demande de confirmation d'une modification de souvenir montre l'ancien et le nouveau texte
  séparément, pour qu'un texte proposé par le modèle ne puisse pas imiter l'ancien.
- Chaque outil de la mémoire s'exécute dans la même transaction que son entrée d'audit. Chaque
  appel d'un outil connu est consigné, même non exécuté, avec son identifiant.
- Une réponse exécute au plus 8 appels d'outil, et un tour retient au plus 3 souvenirs.
- Les souvenirs refusent les sauts de ligne et les caractères invisibles, sont rendus au modèle
  comme des données, et ne sont modifiés ou oubliés que s'ils n'ont pas changé depuis la
  confirmation.
- L'interface valide chaque réponse du cœur avant de l'afficher et ne peut qu'écouter les
  événements, jamais en émettre. Le glisser-déposer natif, qui révélerait les chemins des
  fichiers, est désactivé. Un test refuse toute permission de la fenêtre autre que l'écoute,
  toute CSP permissive et tout événement global qui porterait du contenu.
- En production, `RUST_LOG` est ignorée et le message d'une panique n'est pas journalisé.
- En développement, le corps des requêtes à l'API Claude n'est jamais journalisé, même avec
  `RUST_LOG=trace`.
- Politique de sécurité du contenu complétée (`object-src`, `frame-src`, `base-uri`,
  `form-action`).
- L'installateur ne contient plus les chemins de la machine qui l'a compilé.

[Unreleased]: https://github.com/EnzoTurpin/Nexus/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/EnzoTurpin/Nexus/releases/tag/v0.1.0
