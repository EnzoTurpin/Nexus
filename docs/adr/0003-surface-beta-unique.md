# ADR-0003 : Une seule surface d'API, la surface bêta

**Date** : 2026-12-16  
**Statut** : Accepté

## Contexte

Le SDK expose deux hiérarchies de types : la surface stable et la surface bêta
(`client.beta()`, types `types::beta::messages`). Plusieurs fonctions dont NEXUS a besoin n'existent
qu'en bêta : repli automatique en cas de refus, effort réglable message par message, messages
système temporaires, affichage de la progression entre deux outils, compaction des longues
conversations. Les deux hiérarchies ne se mélangent pas dans une même conversation.

## Décision

- Toutes les requêtes passent par `client.beta()`, dès la phase 1.
- Les bêtas activées sont déclarées dans un seul module de `nexus-agent`, avec pour chacune la
  raison de son usage.

## Conséquences

- Pas de migration de types le jour où une bêta devient nécessaire.
- Une bêta peut changer ou disparaître : le module unique rend l'inventaire et la correction rapides.
- Un en-tête bêta inconnu du SDK reste utilisable via sa variante `Other`.
