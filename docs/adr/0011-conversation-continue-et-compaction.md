# ADR-0011 : Conversation continue et compaction

**Date** : 2026-12-17  
**Statut** : Accepté

## Contexte

Chaque profil garde la même conversation tant que son utilisateur n'en crée pas une nouvelle : pas
de découpage par session ni après une période d'inactivité. Une conversation peut donc durer des
semaines et dépasser la fenêtre de contexte de Claude Opus 5.5 (1 million de jetons), bien avant
quoi son coût par message devient élevé.

L'historique est en ajout seul ([ADR-0004](0004-historique-append-only.md)) : la réflexion conservée
et le cache de prompt exigent que chaque requête prolonge exactement la précédente. Couper ou
résumer l'historique soi-même invaliderait la réflexion des tours suivants.

## Décision

- Les longues conversations sont résumées par la compaction à la demande de l'API (bêta
  `compact-2026-09-04`, déclarée dans le module des bêtas, [ADR-0003](0003-surface-beta-unique.md)).
  C'est l'API qui rédige le résumé : la réflexion des tours conservés reste alors valide.
- Déclenchement : quand l'entrée d'une requête dépasse un seuil (valeur de départ : 200 000 jetons,
  constante de `nexus-agent`), entre deux tours, jamais au milieu d'un tour avec outils.
- La requête de compaction utilise le même modèle, le même `system` et les mêmes `tools` que la
  conversation. Elle résume tout sauf les derniers tours, renvoyés ensuite tels quels.
- Stockage : rien n'est supprimé. Le bloc de compaction est ajouté à la suite, avec l'indice du
  premier message conservé. La requête suivante envoie le dernier bloc de compaction, puis les
  messages qui le suivent. L'historique complet reste en base pour l'affichage et la recherche.
- Les requêtes portent `thinking.block_binding.prefix_mismatch_behavior: "drop_block"` (bêta
  `thinking-binding-controls-2026-08-01`). Toute entrée `input_transformations` est journalisée
  (identifiants seulement) : elle signale un bloc de réflexion perdu, donc une violation de
  l'ajout seul à corriger.
- Changer `system` ou `tools` dans une conversation en cours (mise à jour de NEXUS, outil accordé)
  passe par une compaction complète, sans tour conservé, puis la nouvelle configuration. Remplace
  la règle de l'ADR-0004 selon laquelle ces changements attendaient la conversation suivante.
- « Nouvelle conversation » reste disponible dans l'interface ; l'ancienne est archivée, pas
  supprimée.

## Conséquences

- L'utilisateur ne voit jamais de coupure : NEXUS garde le fil, avec un résumé des échanges anciens.
- Le détail des échanges anciens n'est plus dans le contexte : ce qui doit durer passe par la
  mémoire à long terme (phase 1).
- Une compaction coûte une requête de plus, et le cache repart de zéro après elle.
- Les tests vérifient l'invariant d'ajout seul avec compaction : le test de la documentation
  (compacter, garder un tour, vérifier que `input_transformations` est vide) devient un test
  d'intégration, lancé à la main car il appelle l'API.
- Dépend de deux bêtas, qui peuvent changer : le module unique des bêtas en garde l'inventaire.
