# ADR-0009 : Politique de sécurité des actions

**Date** : 2026-12-17  
**Statut** : Accepté

## Contexte

NEXUS agit sur le PC : fichiers, applications, souris et clavier, puis tâches en plusieurs étapes.
Un modèle de langage peut se tromper ou être manipulé par le contenu qu'il lit (page web, document,
écran). La décision d'agir ne peut donc pas dépendre du seul prompt.

Une première version prévoyait un mode « autonome » qui exécutait les actions sensibles sans
confirmation. Elle est abandonnée : une page web ou un document piégé pourrait alors déclencher un
envoi ou une suppression sans que personne ne valide ([ADR-0010](0010-modele-de-menace.md)).

## Décision

- Chaque outil déclare un niveau de risque :
  - **lecture** : ne change rien (lire un fichier, chercher sur le web) ;
  - **réversible** : se défait facilement (créer une note, ouvrir une application) ;
  - **sensible** : difficile à défaire ou visible par d'autres (envoyer, mettre à la corbeille,
    modifier un fichier) ;
  - **critique** : irréversible ou à fort impact (supprimer définitivement, payer, désinstaller).
- Chaque profil choisit un niveau d'autonomie, **prudent** ou **libre**, protégé par son PIN
  ([ADR-0007](0007-profils.md)).
- La fonction `decide` de `nexus-core`, en Rust, croise les deux :

  | Action | Prudent | Libre |
  |---|---|---|
  | Lecture | autorisée | autorisée |
  | Réversible | confirmée | autorisée |
  | Sensible | confirmée | confirmée |
  | Critique | confirmée | confirmée |
  | Capacité non consentie par le profil | refusée | refusée |

- Aucun réglage ne permet d'exécuter une action sensible ou critique sans confirmation.
- La confirmation est bloquante et se décide dans le cœur Rust : l'outil n'est exécuté qu'après la
  réponse de l'utilisateur, jamais sur la seule foi de l'interface.
- Chaque action est inscrite dans un journal d'audit en insertion seule.
- Un raccourci global d'arrêt d'urgence annule le tour en cours et toute action en attente.
- Les contenus lus par les outils (pages, fichiers, écran) sont des données : ils ne déclenchent
  aucune action sans passer par `decide`.
- Pas d'outil shell avant la phase 5 ; liste blanche, par profil, des applications pilotables.

## Amendement du 2026-12-18

Outils de l'agent (étape 3b), après les revues de code et de sécurité :

- **Atomicité** : un outil qui n'agit que sur la base du profil s'exécute dans la même
  transaction que son entrée d'audit. Une action réussie est donc toujours consignée, et une
  entrée « réussie » correspond toujours à une action faite. Les outils de la phase 2, qui
  agissent hors de la base (fichiers, notifications), ne pourront pas l'être : leur audit
  consignera l'intention avant l'action, puis son issue, à préciser dans un ADR de cette phase.
- **Appels non exécutés** : chaque appel d'un outil connu est consigné, même s'il n'est pas
  exécuté (limite atteinte, réponse coupée, arrêt d'urgence, erreur interne, plantage réparé au
  tour suivant). L'arrêt d'urgence est consigné comme une annulation. L'identifiant de l'appel est
  consigné, pour ne jamais consigner deux fois le même appel.
- **Outils inconnus** : un appel d'outil absent du registre reçoit un résultat d'erreur et n'est
  pas consigné : son nom vient du modèle.
- **Plafonds** : une réponse exécute au plus 8 appels, pour éviter les confirmations accordées
  par lassitude ; un tour retient au plus 3 souvenirs. Les appels en trop sont consignés comme
  non exécutés.
- **Souvenirs** : ils sont rendus au modèle avec un rappel qu'ils sont des données et ne donnent
  jamais d'ordre. Leur texte refuse les sauts de ligne et les caractères invisibles ou de
  contrôle de direction, qui pourraient tromper l'utilisateur dans la demande de confirmation.
  Un souvenir modifié entre la confirmation et l'exécution n'est ni modifié ni oublié.

## Conséquences

- La politique se teste de façon exhaustive : huit combinaisons risque × autonomie, plus le refus
  des capacités non consenties.
- Deux niveaux d'autonomie au lieu de trois : avec les actions sensibles toujours confirmées, un
  niveau intermédiaire ne se distinguerait plus du niveau libre.
- Plus de confirmations qu'avec un vrai mode autonome : c'est le prix de la sécurité. Les tâches en
  plusieurs étapes (phase 5) pourront regrouper leurs confirmations en une seule validation du plan,
  à décider dans un ADR de cette phase.
- L'audit permet de retracer ce que NEXUS a fait, et pour quel profil.

## Amendement du 2026-12-20

Précisé par l'[ADR-0014](0014-session-et-contrat-ipc.md) : une demande de confirmation sans réponse
expire au bout de 2 minutes et vaut refus ; elle est consignée « refusée ». Une réponse ne vaut
que pour sa demande : chaque demande porte un identifiant à usage unique.

## Amendement du 2026-12-22

L'[ADR-0017](0017-ouverture-applications.md) remplace, pour l'ouverture seule, la liste
blanche d'applications par un filtre et une liste de blocage par profil. La liste blanche reste la
règle pour piloter une application (phase 5).

## Amendement proposé le 2026-12-24

L'[ADR-0023](0023-clavier-et-souris.md) règle le clavier et la souris dès la phase 4 : un accord par tâche,
puis un accord de plus pour chaque clic dont le bouton a un nom sensible ou illisible. NEXUS ne sait pas
toujours ce qu'un clic déclenche : la règle « aucune action sensible sans confirmation » y devient un
meilleur effort, dans une fenêtre et des applications choisies par l'utilisateur.
