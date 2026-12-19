# ADR-0004 : Historique des conversations en ajout seul

**Date** : 2026-12-16  
**Statut** : Accepté

## Contexte

Avec Claude Opus 5.5, les blocs de réflexion renvoyés par l'API sont liés au modèle et à la
conversation qui les ont produits : l'API vérifie que l'historique renvoyé prolonge exactement
l'historique précédent. Le cache de prompt ne fonctionne lui aussi que sur un préfixe identique.
Modifier, réordonner ou supprimer un message passé fait perdre la réflexion conservée et le cache,
voire provoque une erreur.

## Décision

- Les messages sont stockés tels qu'envoyés à l'API (JSON des types bêta du SDK), en insertion
  seule : des triggers SQLite refusent `UPDATE` et `DELETE` sur la table des messages.
- `Conversation::append` est la seule mutation possible dans le code.
- Le prompt système et le jeu d'outils (triés, déterministes) sont figés à l'ouverture de la
  conversation.
- Une interruption ne laisse jamais de `tool_use` sans réponse : chacun reçoit un `tool_result`
  « annulé » marqué en erreur. Un message assistant partiel n'est pas enregistré.
- Le contexte variable (date, heure) passe par des messages système temporaires, ajoutés eux aussi
  à la suite.

## Conséquences

- Réflexion conservée et cache valides d'un tour à l'autre : moins de coût, meilleure continuité.
- Un consentement ou un outil accordé en cours de conversation ne prend effet qu'à la conversation
  suivante.
- L'invariant se teste : pour deux requêtes successives, `system` et `tools` sont identiques, et les
  messages de la première forment un préfixe de ceux de la seconde.

## Amendement du 2026-12-18

Mise en œuvre de la boucle d'outils (étape 3b) :

- La réponse de Claude est enregistrée avant l'exécution de ses appels d'outil, puis les résultats
  le sont dans un message `user`. Un plantage entre les deux laisse des `tool_use` sans résultat.
- Au début de chaque tour, la fin de l'historique est réparée par ajout, jamais par suppression :
  des `tool_use` restés sans réponse reçoivent un résultat d'erreur « appel interrompu, issue
  inconnue » ; un message système final, laissé par une réponse interrompue, est suivi d'une
  réponse de remplacement « (réponse interrompue) », car l'API exige qu'un message système précède
  une réponse de Claude ou termine la conversation.
- Une réponse coupée par sa longueur maximale, ou un tour arrêté par la limite d'appels, reçoit
  aussitôt des résultats d'erreur pour ses appels non exécutés.
- Les conversations ouvertes avant l'étape 3b gardent leur liste d'outils vide : les outils
  n'apparaissent qu'à la conversation suivante.
