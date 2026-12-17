# ADR-0009 : Politique de sécurité des actions

**Date** : 2026-12-16  
**Statut** : Proposé

## Contexte

NEXUS agit sur le PC : fichiers, applications, souris et clavier, puis tâches en plusieurs étapes.
Un modèle de langage peut se tromper ou être manipulé par le contenu qu'il lit (page web, document,
écran). La décision d'agir ne peut donc pas dépendre du seul prompt.

## Décision

- Chaque outil déclare un niveau de risque : lecture, réversible, sensible ou critique. Chaque
  profil choisit un niveau d'autonomie : prudent, équilibré ou autonome.
- La fonction `decide` de `nexus-core`, en Rust, croise les deux :

  | Action | Décision |
  |---|---|
  | Lecture | autorisée |
  | Réversible | confirmée en mode prudent seulement |
  | Sensible | confirmée, sauf en mode autonome |
  | Critique | toujours confirmée |
  | Capacité non consentie par le profil | refusée |

- La confirmation est bloquante : l'outil n'est exécuté qu'après la réponse de l'utilisateur.
- Chaque action est inscrite dans un journal d'audit en insertion seule.
- Un raccourci global d'arrêt d'urgence annule le tour en cours et toute action en attente.
- Les contenus lus par les outils (pages, fichiers, écran) sont des données : ils ne déclenchent
  aucune action sans passer par `decide`.
- Pas d'outil shell avant la phase 5 ; liste blanche, par profil, des applications pilotables.

## Conséquences

- La politique se teste de façon exhaustive (douze combinaisons risque × autonomie).
- Plus de confirmations en mode prudent : c'est le prix de la sécurité, ajustable par profil.
- L'audit permet de retracer ce que NEXUS a fait, et pour quel profil.
