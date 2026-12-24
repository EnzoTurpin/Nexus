# ADR-0014 : Session du profil et contrat IPC

**Date** : 2026-12-20  
**Statut** : Accepté

## Contexte

L'agent (`nexus-agent`) et le stockage (`nexus-storage`) existent, mais l'interface ne peut pas
encore s'en servir : `src-tauri` n'expose que la version de l'application. Il faut décider où vit
l'état de l'application (profil actif, tour en cours, confirmations en attente, clé d'API), comment
l'interface parle au cœur Rust, et qui a le droit de faire quoi au premier lancement.

`src-tauri` est exclu du seuil de couverture (CLAUDE.md) : la logique sensible ne doit pas y vivre.

## Décision

### Un crate `nexus-session`, sans dépendance à Tauri

- Il porte l'état de l'application et toute la logique des commandes : profils, PIN, réglages,
  tours, confirmations, clé d'API, et les types échangés avec l'interface (DTO `serde`, codes
  d'erreur). Il est couvert à 80 % comme les autres crates métier.
- `src-tauri` ne garde que la liaison : une commande d'une ligne par opération, le canal de
  streaming, le raccourci global et le menu de l'icône.
- Un seul profil est actif à la fois ([ADR-0007](0007-profils.md)). La session garde son stockage,
  ses réglages (un canal `watch` que l'agent relit avant chaque requête) et son agent, créé au
  premier envoi pour qu'une clé absente n'empêche pas d'ouvrir le profil.
- Verrouiller ou changer de profil annule le tour en cours, attend sa fin, puis détruit la session.
  L'agent d'une session détruite ne permet plus rien.
- Les commandes sont toutes `async` : le hachage du PIN et le Gestionnaire d'identifiants passent
  par `spawn_blocking`, pour ne jamais figer l'interface.

### Streaming et confirmations

- Un tour envoie ses événements par un `tauri::ipc::Channel`, propre à l'appel : message
  enregistré, texte, alerte de budget, appel d'outil, demande et fermeture de confirmation,
  compaction, redémarrage de conversation. Aucun événement global, sauf `emergency-stop`, sans
  contenu.
- Chaque demande de confirmation porte un identifiant à usage unique (compteur de la session) et
  expire en refus au bout de 2 minutes. Une réponse à un identifiant inconnu, expiré ou déjà
  utilisé est refusée. L'expiration est consignée « refusée » dans le journal d'audit
  ([ADR-0009](0009-politique-de-securite.md)).
- Un seul tour à la fois : un envoi pendant un tour est refusé (`TURN_IN_PROGRESS`). L'annulation
  et la réponse à une confirmation ne passent pas par le verrou du tour.

### Erreurs

- Une commande rend un code d'erreur stable (`PIN_REJECTED`, `BUDGET_EXHAUSTED`…), jamais le texte
  d'une erreur interne. Le message affiché vient de `src/i18n/fr.ts`.
- L'erreur complète est journalisée côté Rust, sans contenu. Une erreur du Gestionnaire
  d'identifiants n'est jamais affichée ni journalisée telle quelle : elle peut citer le secret.

### Droits au premier lancement et ensuite

- Tout le monde peut créer un profil, avec ou sans PIN : la famille se fait confiance (décision du
  2026-12-20).
- Le PIN du profil actif est redemandé pour changer ses réglages, son PIN, la clé d'API, et pour
  réinitialiser le PIN de l'autre profil. Un profil sans PIN n'a rien à redemander.
- On ne réinitialise jamais son propre PIN. Le profil réinitialisé voit la trace à son prochain
  déverrouillage ([ADR-0013](0013-registre-des-profils.md)).
- La clé d'API est commune aux profils ([ADR-0008](0008-secrets.md)). Tant qu'aucune clé n'est
  enregistrée, elle se saisit sans profil, dès le premier lancement. Une fois enregistrée, la
  changer ou la supprimer demande un profil déverrouillé et son PIN.

## Conséquences

- Nouveau crate `nexus-session`. Nouvelles dépendances : `keyring-core` et
  `windows-native-keyring-store` (prévues par l'ADR-0008), la fonctionnalité `serde` de `secrecy`,
  et `serde`, `tokio`, `tokio-util` dans `nexus-session` et `src-tauri`.
- Le contrat IPC est figé par des tests : instantané JSON de chaque type, concordance des noms de
  commandes avec `src/constants/IPC_COMMANDS.ts`, et aucune réponse ne contient la clé.
- Quelqu'un qui a accès à la session Windows peut créer un profil sans PIN, puis réinitialiser le
  PIN de l'autre profil. C'est accepté ; la trace laissée au profil réinitialisé le rend visible.
- Une clé enregistrée au premier lancement l'est sans contrôle : n'importe qui à ce moment-là peut
  choisir le compte de facturation. Il ne pourra plus la changer sans PIN ensuite.
- La charge JSON d'une commande qui porte le PIN ou la clé n'est pas effacée de la mémoire : limite
  connue de l'IPC de Tauri.

## Amendement du 2026-12-21 (étape 5b)

Décisions de l'utilisateur après l'audit de sécurité de l'étape 5b :

- **Clé d'API sans profil ni PIN.** Elle se règle dans les paramètres généraux, ouverts depuis
  l'écran des profils sans déverrouiller de profil. `set_api_key` et `delete_api_key` ne prennent
  plus de PIN et n'exigent plus de profil actif. Ceci remplace la dernière puce de « Droits au
  premier lancement et ensuite » et la conséquence sur la clé du premier lancement.
  - Pourquoi : un profil que l'on crée soi-même suffisait à satisfaire la vérification du PIN, qui
    ne protégeait donc rien ; et tout programme de la session Windows peut réécrire l'entrée du
    Gestionnaire d'identifiants.
  - Risque accepté dans le cadre familial : quiconque est devant le PC peut remplacer la clé, et
    les conversations partent alors sur le compte Anthropic de cette clé.
- **Noms affichés.** Ils n'acceptent que l'alphabet latin (accents compris), les chiffres,
  l'espace, le tiret et l'apostrophe. Deux profils ne peuvent pas porter des noms qui se lisent
  pareil : casse, accents et espaces ignorés, I, l et 1 confondus, ainsi que O et 0. Erreur
  `DISPLAY_NAME_TAKEN`. Un profil ne peut donc plus en imiter un autre sur l'écran de choix, ni
  signer une réinitialisation de PIN du nom d'un autre.

## Précisions du 2026-12-21 (clôture de l'étape 5)

Constats faits pendant l'étape 5, sans changer les décisions :

- **Écoute des événements.** La fenêtre n'a que `core:event:allow-listen` et
  `core:event:allow-unlisten`. Ces permissions n'ont pas de portée : une fenêtre autorisée
  écoute tous les événements globaux. Ceux-ci restent donc sans contenu (`emergency-stop`
  seulement), et un test de `src-tauri` tient la liste des permissions. Le contenu d'un tour
  passe par le `Channel` de l'appel.
- **Identifiants de confirmation.** Le compteur n'est pas « de la session » : il est partagé par
  toutes les sessions de l'application. Un identifiant émis pour un profil ne peut donc jamais
  désigner une demande d'un autre profil, même après un changement de profil.
- **Réinitialisation du PIN.** Elle est refusée quand le profil visé n'a pas de PIN
  (`NO_PIN_TO_RESET`) : la trace ne note que de vraies réinitialisations. Les traces partent vers
  l'interface de la plus récente à la plus ancienne.
- **Clé d'API et profil ouvert.** Le cœur refuse `set_api_key` et `delete_api_key` tant qu'un
  profil est ouvert (`PROFILE_OPEN`). La vérification et l'écriture se font sous le verrou de la
  session : aucun profil ne s'ouvre entre les deux. Un tour ne voit donc jamais sa clé changer.
  Ce n'est pas une barrière contre un script injecté dans la WebView : il peut verrouiller le
  profil, changer la clé, puis rouvrir un profil sans PIN.
- **Réglages.** Le cœur refuse une capacité nouvellement consentie qu'aucun outil n'exerce
  (`UNAVAILABLE_CAPABILITY`) et un budget hors de 0,01 $ à 99 999,99 $ (`INVALID_BUDGET`).
- L'interface de l'étape 5 est décrite dans l'[ADR-0015](0015-interface.md).
