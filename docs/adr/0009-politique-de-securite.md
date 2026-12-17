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

## Conséquences

- La politique se teste de façon exhaustive : huit combinaisons risque × autonomie, plus le refus
  des capacités non consenties.
- Deux niveaux d'autonomie au lieu de trois : avec les actions sensibles toujours confirmées, un
  niveau intermédiaire ne se distinguerait plus du niveau libre.
- Plus de confirmations qu'avec un vrai mode autonome : c'est le prix de la sécurité. Les tâches en
  plusieurs étapes (phase 5) pourront regrouper leurs confirmations en une seule validation du plan,
  à décider dans un ADR de cette phase.
- L'audit permet de retracer ce que NEXUS a fait, et pour quel profil.
