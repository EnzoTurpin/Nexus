# ADR-0015 : Interface de la phase 1

**Date** : 2026-12-21  
**Statut** : Accepté  
**Amendement** : [ADR-0021](0021-refonte-interface.md) (police, D3)

## Contexte

L'étape 5 de la phase 1 relie l'interface React au cœur Rust par le contrat IPC de
l'[ADR-0014](0014-session-et-contrat-ipc.md) : choix du profil, chat en streaming, boîte de
confirmation et réglages. Les maquettes (six écrans) précédaient la plupart des décisions du cœur
et s'en écartaient sur plusieurs points (trois niveaux d'autonomie, fonctions des phases futures,
dernière activité sur les cartes de profil).

Quinze décisions (D1 à D15) ont été validées par l'utilisateur le 2026-12-21, avant le code ;
d'autres ont été prises pendant les livraisons 5a à 5f-3. Cet ADR les rassemble.

## Décision

### Ce que l'interface montre

- **D1. Autonomie à deux niveaux**, Prudent et Libre, comme l'[ADR-0009](0009-politique-de-securite.md).
  Chaque niveau dit ce qu'il permet. La maquette à trois niveaux est à corriger.
- **D2. Rien des phases futures** n'apparaît, sauf les capacités sans outil, grisées « bientôt »
  dans les réglages.
- **D6. Texte brut partout** : ni Markdown rendu, ni lien cliquable, ni HTML inséré. Le texte
  du modèle et le détail d'une confirmation s'affichent avec `unicode-bidi: plaintext`.
  *Amendement proposé le 2026-12-23, à la demande de l'utilisateur :* les réponses de NEXUS sont mises en
  forme (gras, italique, titres, listes, code) par des éléments React, sans HTML inséré ni bibliothèque.
  L'adresse d'un lien titré reste visible. Les messages de l'utilisateur et les confirmations restent
  en texte brut.
- **D7. Historique** : la conversation ouverte, limitée à ses 200 dernières entrées
  (`HISTORY_LIMIT`), sans pagination. C'est une dérogation à la règle des 50 éléments de
  CLAUDE.md : une seule conversation continue ([ADR-0011](0011-conversation-continue-et-compaction.md)),
  compactée au-delà d'un seuil, dont l'utilisateur relit surtout la fin.
- **D8. Pas d'écran des souvenirs** en phase 1 : il attend un schéma qui garde la provenance de
  chaque souvenir.
- **D11. Pas de verrouillage d'inactivité** en phase 1.
- **D13. Cartes de profil** : le nom et la présence d'un PIN, sans dernière activité ni
  autonomie, que l'écran de choix montrerait à tous.

### Parcours

- **D12. Premier lancement** : la clé d'API, avec « Plus tard », puis le premier profil.
- Ensuite, un menu « Paramètres » en bas de l'écran des profils règle la clé d'API sans profil ni
  PIN (amendement de l'ADR-0014 du 2026-12-21).
- **D14. Identifiant de profil** dérivé du nom affiché (`-2`, `-3` en cas de doublon), jamais
  saisi.
- **D10. Confirmation en boîte modale** (`showModal`). Le focus va sur « Refuser », et Échap
  refuse. Une demande qui arrive pendant les réglages ramène à la conversation.
- **Réglages du profil ouvert**, depuis l'écran principal. Ils montrent la dépense du mois face
  au budget (**D9**, commande `monthly_usage`), puis le nom, l'autonomie, les capacités, le
  budget et le code PIN. Le PIN du profil est redemandé pour enregistrer.
- La conversation reste montée sous les réglages : une réponse en cours continue de s'écrire.
- **Code PIN** :
  - le poser, le changer (l'actuel redemandé, le nouveau saisi deux fois) ou le retirer ;
  - retirer celui d'un autre profil, en redonnant le sien, ou, sans PIN, en cochant une
    confirmation qui nomme ce profil ;
  - le cœur refuse de réinitialiser un profil qui n'a pas de PIN ;
  - le profil réinitialisé voit à l'ouverture la réinitialisation la plus récente et leur
    nombre.

### Construction

- **D3. Polices** Space Grotesk et Inter en woff2 versionnés dans `src/assets/fonts/` (licence
  OFL), sans dépendance ni requête réseau.
- **D4. État de l'application** : un `Context` et un `useReducer`, sans bibliothèque d'état.
  L'état de chaque écran reste local.
- **D5. Tests** : `@testing-library/user-event` (dépendance de développement) pour les parcours
  au clavier et à la souris.
- **D15. Organisation** :
  - les textes sont découpés par module dans `src/i18n/fr/` et rassemblés dans `src/i18n/fr.ts` ;
  - les appels au cœur passent tous par `src/services/`, qui valide chaque réponse ;
  - ESLint interdit `@tauri-apps/*` et les globales de Tauri ailleurs.
- **Permissions Tauri** : seulement `core:event:allow-listen` et `core:event:allow-unlisten`,
  pour l'événement `emergency-stop`. Jamais `core:event:default` ni `global-shortcut:*` : un
  test de `src-tauri` le vérifie.
- **Accessibilité (WCAG 2.1 AA)** :
  - le focus suit chaque changement d'écran et chaque élément qui disparaît ;
  - après un refus, il va au champ à corriger, sans bouger pendant la frappe ;
  - les boutons occupés restent focalisables (`aria-disabled`) ;
  - les annonces passent par des régions d'état toujours présentes ;
  - aucune information n'est portée par la seule couleur.
- **Secrets dans l'interface** : un PIN ou une clé n'est jamais affiché, ni gardé dans l'état
  une fois envoyé, ni journalisé. Les erreurs se réduisent à un code traduit.

## Conséquences

- Les maquettes divergent du produit sur l'autonomie, les phases futures et les cartes de
  profil : à corriger avant d'en faire la référence de la phase 2.
- Une conversation de plus de 200 entrées n'est pas relisible en entier à l'écran ; son début
  reste en base et dans le résumé de compaction.
- Sans verrouillage d'inactivité, un profil ouvert le reste tant qu'on ne change pas de profil.
- Quiconque est devant le PC peut, en quelques clics, créer un profil sans PIN et retirer le PIN
  d'un autre. Le PIN protège d'un proche curieux, pas d'un attaquant
  ([ADR-0007](0007-profils.md), [ADR-0013](0013-registre-des-profils.md)) : la seule parade est
  la trace montrée au profil visé.
- L'interface met à jour son état après un succès du cœur sans le relire : le cœur reste
  l'arbitre de chaque PIN et de chaque réglage.
- Plusieurs points sont reportés dans la [feuille de route](../roadmap.md) :
  - **interface** : écran des souvenirs, verrouillage d'inactivité, état du PIN relu après un
    succès ;
  - **à vérifier au lancement** : le focus gardé dans la boîte modale par WebView2 ;
  - **code** : découpage des composants de plus de 50 lignes.
