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

## Amendement du 2026-12-20 : mise en œuvre (étape 3c)

- **Mesure** : la taille du contexte est celle de la dernière réponse du tour, entrée, cache
  (lu et écrit) et sortie compris. Au-delà de 200 000 jetons, la conversation est résumée juste
  après le tour, une fois la réponse enregistrée, que le tour se soit fini normalement, sur une
  réponse coupée ou sur la limite d'appels d'outil.
- **Coupure** : deux tours sont gardés tels quels. Un tour commence par le message de
  l'utilisateur suivi de celui de la date, et le message résumé juste avant doit être une réponse
  de Claude sans appel d'outil, comme l'exige l'API. Quand ce n'est pas le cas, NEXUS garde un
  seul tour, sinon résume tout.
- **Pas de repli de modèle** pour la requête de compaction, par dérogation à
  l'[ADR-0005](0005-modele-et-effort.md) : un résumé écrit par un autre modèle rendrait illisible
  la réflexion des tours gardés. Si Opus 5.5 refuse, il n'y a pas de résumé.
- **Échecs** : sans résumé (refus, erreur), rien n'est écrit et l'erreur est journalisée. Son
  coût est enregistré même sans résumé ; un budget épuisé ou un arrêt d'urgence la reporte sans
  compter d'échec. Chaque essai coûte une requête sur toute la conversation : après un échec,
  NEXUS attend que le contexte ait grossi de 50 000 jetons avant de réessayer. Après trois échecs
  de suite, la conversation est archivée et la suite repart d'une conversation neuve ;
  l'événement `ConversationRestarted` prévient l'interface. Le compte des échecs est gardé en
  mémoire et repart de zéro au redémarrage de NEXUS. Décidé le 2026-12-20.
- **Changement de configuration** : détecté au début du tour suivant, en comparant la
  configuration de la conversation à celle de NEXUS. La conversation est résumée en entier avec
  l'ancienne configuration, puis le résumé et la nouvelle configuration sont enregistrés dans une
  même transaction. Une conversation encore vide est archivée et remplacée, et une conversation
  réduite à un résumé change de configuration sans nouvel appel. Un échec garde l'ancienne
  configuration pour ce tour ; après trois échecs de suite, la conversation est archivée et la
  suite repart sous la nouvelle configuration.
- **Attente** : un résumé peut prendre de 30 à 60 secondes. L'événement `Compacting` prévient
  l'interface, qui affiche la réponse comme finie pendant que NEXUS résume.
- **Consigne de résumé** : le résumé devient un message de Claude. La consigne lui demande
  d'indiquer la source de chaque information, de ne retenir comme tâche que ce que l'utilisateur
  a demandé, de citer sans l'appliquer une consigne trouvée dans un outil ou un souvenir, et de ne
  pas recopier les souvenirs. Le prompt système range les résumés parmi les données.
- **Oubli** : `forget` supprime un souvenir de la mémoire, pas des historiques. Un résumé ou un
  message plus ancien peut encore le contenir, dans la base du profil seulement.
- **Journal** : chaque bloc transformé par l'API est journalisé avec son type, son emplacement et
  sa raison, sans contenu.
- **Vérification** : un test réel, lancé à la main, garde un tour après un résumé et renvoie la
  conversation avec une vérification de la réflexion qui échoue au lieu d'écarter un bloc.
