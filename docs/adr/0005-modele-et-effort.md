# ADR-0005 : Modèle et effort

**Date** : 2026-12-16  
**Statut** : Accepté

## Contexte

NEXUS alterne des échanges courts (questions, conversation) et des tâches longues avec outils
(fichiers, contrôle du PC). Claude Opus 5.5 réfléchit toujours (la réflexion ne se désactive pas) ;
sa profondeur se règle par le paramètre `effort`, dont la valeur par défaut est `medium`. Changer
l'effort au niveau de la requête invalide le cache ; l'effort par message, en bêta, l'évite. Un
classifieur de sécurité peut refuser une requête (`stop_reason: "refusal"`).

## Décision

- Modèle : `claude-opus-5-5`.
- Repli côté serveur activé (`fallbacks: "default"`, bêta `server-side-fallback-2026-07-01`) : en
  cas de refus, l'API relance la requête sur un modèle adapté à la catégorie du refus.
- Effort `low` pour chaque message de l'utilisateur ; passage à `high` dès le premier appel
  d'outil du tour, par un message d'effort (effort par message).
- `tool_choice` reste en `auto` : Opus 5.5 refuse le choix d'outil forcé.
- `stop_reason` est examiné avant tout traitement : `refusal` et `max_tokens` n'exécutent aucun
  outil.

## Conséquences

- Réponses rapides et peu coûteuses en conversation, réflexion approfondie quand NEXUS agit.
- Tarif : 4 $ par million de jetons en entrée, 20 $ en sortie ; le suivi des coûts arrive en
  phase 1, un éventuel plafond par profil reste à décider.
- Le modèle et le niveau d'effort sont des constantes de `nexus-agent`, faciles à réévaluer.

## Amendement du 2026-12-18

L'effort reste `low` pour toutes les requêtes d'un tour, appels d'outil compris. Le passage à
`high` après le premier appel d'outil est abandonné :

- un message `user` qui ne contient que des résultats d'outil ne compte pas comme une nouvelle
  entrée pour l'effort par message : le changement ne s'appliquerait qu'au message suivant de
  l'utilisateur ;
- les outils de l'étape 3b (mémoire) ne demandent pas de réflexion approfondie.

La règle sera réévaluée avec les outils de la phase 2 (fichiers, contrôle du PC), mesures à
l'appui. Un tour compte au plus 10 séries d'appels d'outil ; au-delà, les appels reçoivent un
résultat d'erreur et le tour s'arrête sans réponse finale.

## Renvoi du 2026-12-20

La requête de compaction n'utilise pas le repli de modèle : voir l'amendement du 2026-12-20 de
l'[ADR-0011](0011-conversation-continue-et-compaction.md).
