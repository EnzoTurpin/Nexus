# Feuille de route

Chaque phase livre une application utilisable. Les crates Rust naissent avec la phase qui en a
besoin (voir [ADR-0001](adr/0001-workspace-tauri-react.md)).

| Phase | Contenu | Statut |
|---|---|---|
| 0 | Fondations | terminée |
| 1 | Cerveau, chat, profils, mémoire | terminée (v0.1.0) |
| 2 | Notes, tâches et rappels ; applications ; fichiers ; recherche web | terminée |
| 3 | Voix locale | terminée |
| 4 | Vision de l'écran et contrôle du PC | en cours |
| 5 | Tâches complexes, routines, installateur | à venir |

## Phase 0 : fondations

- Workspace Cargo, crate `nexus-core` (horloge injectable), application Tauri 2 avec interface React.
- Fenêtre principale, icône dans la zone de notification, instance unique, journaux quotidiens.
- Outillage : lint, formatage, tests et couverture côté Rust et TypeScript, `cargo deny`, CI GitHub Actions.
- Documentation : README, CHANGELOG, ADR 0001 à 0010, addendum Rust de CLAUDE.md, sous-agents.

Critères de fin : tous les contrôles au vert ; `npm run app:dev` ouvre la fenêtre, qui affiche la
version lue par IPC ; l'icône de notification et son menu fonctionnent ; un second lancement ramène
la première instance ; un fichier journal est écrit sans donnée personnelle ; `npm run app:build`
produit l'installateur NSIS.

## Phase 1 : cerveau, chat, profils, mémoire

1. `nexus-core` : profils, niveaux de risque et d'autonomie, fonction `decide`
   ([ADR-0009](adr/0009-politique-de-securite.md)).
2. `nexus-storage` : registre commun des profils avec PIN haché
   ([ADR-0013](adr/0013-registre-des-profils.md)) et une base SQLite par profil, migration v1
   (conversations, messages, compaction, configuration figée, mémoire, audit, consommation),
   triggers qui interdisent la modification de l'historique et de l'audit.
3. `nexus-agent`, en trois livraisons :
   - 3a : client du SDK `anthropic`, conversation append-only avec message de date, réponses en
     streaming et annulation, repli de modèle, coût par itération et budget mensuel ;
   - 3b : registre d'outils, politique de sécurité et confirmation, journal d'audit, outils
     mémoire, effort bas pendant tout le tour ([ADR-0005](adr/0005-modele-et-effort.md)) ;
   - 3c : compaction des longues conversations et changement de configuration
     ([ADR-0011](adr/0011-conversation-continue-et-compaction.md)), livrée le 2026-12-20.
4. Raccordement de l'agent à l'application, en trois livraisons :
   - 4a : l'agent relit les réglages du profil avant chaque requête, structure la demande de
     confirmation, signale l'archivage d'un historique illisible et consigne « échoué » un outil
     dont la transaction est annulée ;
   - 4b : crate `nexus-session` (session du profil actif, courtier de confirmation, clé d'API
     dans le Gestionnaire d'identifiants Windows) et commandes Tauri du contrat IPC ;
   - 4c : arrêt d'urgence sur un raccourci global et dans le menu de l'icône ; étape 4
     livrée le 2026-12-20.
5. Interface : choix du profil, chat en streaming, boîte de confirmation, réglages
   ([ADR-0015](adr/0015-interface.md), accepté), en six livraisons de 5a à 5f ; étape 5 livrée
   le 2026-12-21.

Phase 1 terminée le 2026-12-21 (v0.1.0), après un essai complet avec une clé d'API : chat,
mémoire, boîte de confirmation, bouton « Arrêter » et Ctrl+Alt+Échap.

## Phase 2 : organisation, applications, fichiers, recherche web

Ordre choisi le 2026-12-21 : organisation, puis applications, puis fichiers, puis recherche web
(outils serveur d'Anthropic).

6. Organisation : notes, tâches et rappels ([ADR-0016](adr/0016-organisation-notes-taches-rappels.md),
   accepté), en quatre livraisons ; étape 6 livrée le 2026-12-22 :
   - 6a : notes (écrire, lire ou chercher, modifier, supprimer), migration v2 de la base du
     profil ; capacité « Notes, tâches et rappels » accordée aux nouveaux profils ;
   - 6b : tâches (ajouter, lister, marquer faites ou à faire, modifier, supprimer), migration
     v3 ;
   - 6c : rappels, en deux livraisons : 6c-1 programmer, lister et annuler un rappel, migration
     v4 du profil et v2 du registre (index des échéances, sans texte) ; 6c-2 ordonnanceur et
     notifications Windows, effacées au verrouillage, registre v3 ;
   - 6d, en deux livraisons : 6d-1 démarrage avec Windows, registre v4 ; 6d-2 rappels manqués,
     signalés par une notification groupée et une bannière, base v5 du profil.

Points reportés par la revue de 6a :

- fait : la boîte de confirmation d'une modification surligne ce qui change entre l'ancien et le
  nouveau texte, et garde les boutons visibles quand les deux sont longs ;
- avant les outils web et fichiers : toute création (note, tâche, rappel) faite dans un tour qui a
  lu un contenu extérieur demande confirmation, comme un souvenir ;
- l'audit pourrait consigner l'identifiant de l'élément visé, sans son texte ;
7. Lancement d'applications ([ADR-0017](adr/0017-ouverture-applications.md), accepté), en deux
   livraisons ; étape 7 livrée le 2026-12-22 :
   - 7a : lecture des applications de Windows, filtre et liste dans les réglages du profil ;
   - 7b : outils pour chercher et ouvrir une application, tout étant ouvert sauf ce que le profil
     bloque, base v7, capacité « Ouvrir des applications » activée.
8. Fichiers ([ADR-0018](adr/0018-fichiers.md), accepté), en quatre livraisons ; étape 8 livrée le
   2026-12-22 :
   - 8a : dossiers autorisés dans les réglages de chaque profil, aucun par défaut, base v8 ;
   - 8b : lister, chercher et lire des fichiers texte, capacité « Lire des fichiers » décochée au
     départ ;
   - 8c : créer, renommer, déplacer, modifier et mettre à la corbeille, après trois protections
     demandées par l'audit de 8b (chemin réel du fichier ouvert, liens physiques, nom stable des
     dossiers autorisés) ;
   - 8d : lire les PDF et les documents Word, dans un processus à part et borné, après comparaison
     de leurs bibliothèques.
9. Recherche web ([ADR-0019](adr/0019-recherche-web.md)), en deux livraisons :
   - 9a (faite) : chercher, dans une requête à part qui ne contient que les mots cherchés, sources cliquables,
     base v10 ; accord demandé à chaque recherche après la lecture d'un fichier ;
   - 9b (faite) : lire une page donnée par l'utilisateur ou trouvée par une recherche, avec les mêmes accords.

Points reportés par l'audit de sécurité de l'étape 2 :

- étape 4 : le filtre des journaux garde `anthropic::http::body=off`, cible du SDK qui journalise
  les prompts au niveau `trace` ;
- fait en 4b : les réglages et le déverrouillage montrent au profil les réinitialisations de
  son PIN ;
- fait (création du profil, puis 5f-3) : au choix du PIN, l'interface déconseille de reprendre
  le code d'une carte ou d'un téléphone.

Points reportés par la revue de l'étape 3b :

- fait en 4a : les réglages du profil sont relus avant chaque requête et chaque appel d'outil ;
- fait en 4a : la demande de confirmation sépare l'action et le détail ; fait en 4b : elle porte un
  identifiant à usage unique et expire en refus au bout de 2 minutes ;
- reporté après la phase 1 (ADR-0015, D8) : écran des souvenirs, qui montre d'où vient
  chacun ;
- phase 2 : retenir un souvenir après avoir lu un contenu extérieur demande toujours
  confirmation ([ADR-0009](adr/0009-politique-de-securite.md), à amender) ;
- pas de filtre des mots de passe dans les souvenirs : une heuristique bloquerait des faits
  légitimes sans arrêter un secret reformulé.
- fait en 4a : quand un historique illisible est archivé, l'agent émet
  `ConversationRestarted(HistoryUnreadable)` ; fait en 5d : l'interface prévient que la conversation
  repart de zéro. Les appels restés sans résultat dans l'ancienne ne sont pas consignés : son
  historique ne se relit plus, par définition ;
- fait en 4a : un échec d'outil qui fait annuler toute la transaction par SQLite (disque plein) est
  consigné « échoué » plutôt que « non exécuté » ;
- avec l'écran des souvenirs (reporté, ADR-0015) : le stockage vérifie lui-même les caractères
  des souvenirs, pour l'écran qui les modifie ;
- la protection « souvenir inchangé depuis la confirmation » devient obligatoire si la
  politique cesse un jour de confirmer la modification et l'oubli ;
- limite connue : un appel orphelin est consigné avec la décision des réglages actuels, pas de
  ceux du tour interrompu ;
- pas de plafond pour les modifications et les oublis de souvenir par message : chacun reste
  confirmé, décidé le 2026-12-18.

Points reportés par la revue de l'étape 4a :

- fait en 4b : la session garde l'émetteur des réglages tant que l'agent existe ; s'il disparaît,
  l'agent ne permet plus rien (aucune capacité, budget nul) ;
- prochaine version du schéma : index unique sur l'identifiant d'appel du journal d'audit, et
  raison du « non exécuté » (capacité retirée après l'approbation, refus, limite) ;
- fait en 7b : avant les outils qui agissent hors de la base (fichiers, clavier, souris) : distinguer un échec
  du stockage avant l'action (« non exécuté ») d'un échec après (« échoué »), et dire dans
  `PreparedCall::execute` que seuls les effets sur la base sont annulés ;
- fait en 4b : les clés des actions à confirmer (`tools.memory.remember`, etc.) ont leur texte
  dans `src/i18n/fr.ts`.

Points reportés par l'étape 5a :

- 5d : un événement de tour écarté (forme hors contrat) est signalé à l'écran du chat, qui
  prévient que la réponse peut être incomplète ; vérifier que chaque `Channel` est libéré en fin
  de tour ;
- fait en 5e : le cœur refuse une demande de confirmation dont le `detail` ou le `replaced`
  dépasse 2 000 caractères, et marque leurs caractères cachés avec la liste des outils ;
  l'interface les affiche en texte brut, à part du libellé d'action et de risque, qui viennent
  de clés i18n ;
- à proposer : directive CSP `require-trusted-types-for 'script'`, qui bloquerait toute
  insertion de HTML à l'exécution ;
- fait à la clôture de l'étape 5 : l'ADR-0014 note que `core:event:allow-listen` n'a pas de portée
  (toute fenêtre autorisée écoute tous les événements) et que les événements globaux restent
  donc sans contenu, règle tenue par un test de `src-tauri` ;
- `listen` en échec n'est pas retenté : l'interface le signale et demande de redémarrer.

Points reportés par l'étape 5c :

- fait en 5d : les tours s'ajoutent à l'écran sans relire l'historique ; la liste ne suit la
  réponse que si l'utilisateur était en bas ; une région annonce l'activité puis « NEXUS a
  répondu. », pas la réponse entière ;
- fait en 5d : après un refus, les messages restent à l'écran avec un avis ;
- après un repli de modèle, le texte du modèle qui a refusé reste dans l'historique ; le
  flux en direct doit montrer le même texte, ou les deux l'écarter (à trancher) ;
- la réparation d'une réponse interrompue enregistre « (réponse interrompue) » en français dans
  la base, hors de `src/i18n` : c'est le texte renvoyé à l'API ;
- 200 messages sans pagination (décision D7, dérogation à la règle des 50 éléments de
  CLAUDE.md) : notée dans l'ADR-0015 ; un repère pourrait signaler les messages que la
  compaction a résumés.

Points reportés par le premier essai de l'application (2026-12-21) :

- à essayer avec une clé d'API : chat en streaming, arrêt d'urgence (Ctrl+Alt+Échap), boîte de
  confirmation et son focus gardé par WebView2 ;
- les profils créés avant le 2026-12-21 gardent la capacité « Notes, tâches et rappels », cochée
  et grisée « bientôt » dans leurs réglages.

Points reportés par l'étape 5f-3 :

- après un succès, `hasPin` est mis à jour dans l'état de l'interface sans relire le cœur ;
  relire `active_profile` et `list_profiles`, ou les relire après un `PIN_REJECTED` reçu alors
  que l'interface croit le profil sans PIN (sinon chaque essai compte un échec) ;
- des essais faux dans les formulaires des réglages verrouillent le PIN comme à l'ouverture,
  jusqu'à 1 h : le message `PIN_LOCKED` pourrait le dire ;
- `PinField` met `autoComplete="off"`, que Chromium ignore souvent sur un champ mot de passe :
  vérifier que WebView2 ne propose pas d'enregistrer le PIN, ou passer à `new-password` ;
- fait : les sept composants de plus de 50 lignes sont découpés, et la règle ESLint
  `max-lines-per-function` (50 lignes) protège désormais `src/`.

Points reportés par l'étape 5f-2 :

- fait en 5f-3 : gestion du PIN dans les réglages du profil (poser, changer, retirer,
  réinitialiser celui de l'autre profil) ;
- fait : une demande de confirmation qui arrive pendant les réglages ramène à la conversation, et
  les changements non enregistrés attendent dans les réglages, sans les codes PIN ;
- fait : le cœur refuse une capacité sans outil qui n'était pas déjà accordée
  (`UNAVAILABLE_CAPABILITY`) ;
- fait : le cœur borne le budget entre 0,01 $ et 99 999,99 $ (`INVALID_BUDGET`) ; la borne ne vaut
  qu'à l'entrée IPC : la porter par un type `MonthlyBudget` dans `nexus-core` ;
- le verrou de la session reste tenu sans délai pendant l'écriture de la clé au Gestionnaire
  d'identifiants : un appel bloqué figerait l'écran des profils (borner par un `timeout`) ;
- après un changement de clé, prévenir le profil à son prochain déverrouillage ;
- `Session::close` pose `closed` sans prendre le verrou du stockage : une lecture
  (`monthly_usage`, `conversation_history`) peut encore aboutir juste après le verrouillage ;
  `update_profile_settings` peut aussi réécrire les réglages d'une session fermée, sans effet ;
- la consommation affichée n'est relue qu'à l'ouverture des réglages et après un
  enregistrement : un tour qui se termine pendant ce temps ne la met pas à jour.

Points reportés par l'étape 5f-1 :

- fait : le cœur refuse `set_api_key` et `delete_api_key` quand un profil est ouvert
  (`PROFILE_OPEN`) ;
- « Retour aux profils » reste actif pendant un enregistrement : l'utilisateur ne voit alors ni
  la confirmation ni l'échec ;
- sans aucun profil, l'écran des profils montre la création et pas le bouton « Paramètres » :
  une clé remise à plus tard se saisit après la création du premier profil.

Points reportés par l'étape 5e :

- les caractères cachés sont listés à la main (format Cf, invisibles connus) : filtrer plutôt
  sur les propriétés Unicode `Default_Ignorable_Code_Point`, au prix d'une dépendance ;
- fait à la clôture de l'étape 5 : l'ADR-0014 parlait d'un compteur d'identifiants « de la session »,
  le code le partage entre toutes les sessions (un identifiant d'un profil ne vise jamais une
  demande d'un autre) ;
- le courtier annonce `confirmationClosed` (`answered`) avant de transmettre la réponse : si
  le tour s'est arrêté entre-temps, l'action n'a pas lieu (issue sûre) ;
- une demande que l'interface juge hors contrat n'ouvre aucune boîte : elle expire en refus au
  bout de 2 minutes, l'écran ne montre que l'avis « réponse incomplète » ;
- le fond inerte et le focus gardé dans la boîte viennent de WebView2 (`showModal`) : jsdom
  ne les simule pas, à vérifier au lancement de l'application.

Points reportés par l'étape 5d :

- fait : un message que le cœur refuse avant de l'enregistrer (`TURN_IN_PROGRESS`, budget épuisé…)
  est marqué « non envoyé », d'après l'événement `messageStored` du tour ;
- après `conversationRestarted`, l'écran garde les messages de l'ancienne conversation sous
  l'avis ;
- coller plusieurs mégaoctets dans le champ recompte les caractères à chaque frappe (aucune
  limite `maxLength`, le cœur comptant en caractères Unicode) ;
- fait en 5e : texte du modèle et vraies confirmations restent séparés (boîte modale
  dédiée) ; `unicode-bidi: plaintext` aussi sur le détail d'une confirmation.

Points reportés par l'étape 5b :

- fait : noms de profil en alphabet latin seulement, et refus d'un nom qui se lit comme celui
  d'un autre profil, à la création comme au renommage (amendement de l'ADR-0014) ; des profils
  créés avant la règle peuvent encore porter des noms semblables ;
- fait : la clé d'API se règle sans profil ni PIN (amendement de l'ADR-0014) ; fait en 5f :
  menu « Paramètres » en bas de l'écran des profils, avec la clé d'API ;
- le cœur garde tout l'historique des réinitialisations de PIN sans acquittement : l'interface
  montre la dernière et le total à chaque déverrouillage ;
- deux cartes de profil peuvent lancer un déverrouillage en même temps ; le cœur sérialise la
  session, mais l'interface pourrait désactiver les autres cartes pendant un envoi.

Points reportés par l'étape 4c :

- fait en 5b : l'écran principal prévient quand le raccourci est indisponible, et NEXUS retente
  son enregistrement à chaque déverrouillage ;
- fait en 5a et 5b : l'interface écoute l'événement `emergency-stop`, ce qui demande la permission
  `core:event:allow-listen` dans `capabilities/default.json` ; elle prévient si le raccourci est
  indisponible (`emergency_shortcut_status`) ;
- fait en 5a : n'accorder que `core:event:allow-listen` et `allow-unlisten`, jamais
  `core:event:default` ni `global-shortcut:*` (un test de `src-tauri` le vérifie) ; prévenir au
  démarrage quand le raccourci est pris, et retenter son enregistrement au déverrouillage ;
- avant les outils qui agissent sur le PC (phase 2) : un arrêt d'urgence bloque aussi les tours
  suivants jusqu'à une action de l'utilisateur, et il n'attend plus le verrou de session pendant
  un changement de profil ;
- adaptateur clavier (`nexus-windows`) : refuser d'injecter Ctrl+Alt+Échap ; vérifier que le
  raccourci répond quand une fenêtre administrateur a le focus ;
- le raccourci n'est pas configurable : Ctrl+Alt+Échap, ou le menu de l'icône s'il est pris.

Points reportés par l'étape 4b :

- fait en 5c : l'interface affiche l'historique de la conversation au déverrouillage (commande
  `conversation_history`) ;
- limite connue : la charge JSON d'une commande qui porte le PIN ou la clé n'est pas effacée de
  la mémoire ([ADR-0014](adr/0014-session-et-contrat-ipc.md)) ;
- avant une deuxième fenêtre : manifeste des commandes (`AppManifest` dans `build.rs`) et
  permissions `allow-<commande>` par fenêtre dans `capabilities/`, pour qu'une surcouche ne
  puisse pas appeler `set_api_key` ni `reset_pin` ;
- en développement seulement : `api_key_status` ne voit pas la clé lue dans `ANTHROPIC_API_KEY`.

Points reportés par l'étape 3c :

- fait en 5d : à l'événement `Compacting`, l'interface affiche la réponse comme finie et indique
  « compaction en cours » jusqu'au retour de `send`, qui peut prendre une minute ; à
  l'événement `ConversationRestarted`, elle prévient que la conversation repart de zéro ;
- fait en 4c : l'arrêt d'urgence interrompt aussi une compaction en cours (la compaction annulée
  est retentée au tour suivant) ;
- sans objet tant qu'un seul agent écrit dans une base (instance unique, un seul profil actif) :
  si plusieurs agents la partagent un jour, la compaction vérifie que la conversation n'a pas
  avancé depuis la lecture du contexte résumé ;
- phase 2 : un tour relit la conversation trois à quatre fois ; un contexte lu une seule fois
  suffirait ;
- phase 2 : la coupure de la compaction reconnaît aussi les appels d'outils serveur
  (`server_tool_use`, `mcp_tool_use`) s'ils arrivent.

## Phases 2 à 5

| Phase | Livrables | Risques |
|---|---|---|
| 2 | Notes, tâches et rappels (ordonnanceur persistant, rattrapage au démarrage, lancement avec Windows) ; fichiers (dossiers autorisés, chemins canonicalisés, jonctions refusées, corbeille) ; index des applications ; recherche web | notifications Windows invisibles tant que l'application n'est pas installée ; contournement de chemins ; coût des recherches ; le dossier de données de NEXUS est interdit à l'outil fichiers, et écrire en mémoire après avoir lu un contenu extérieur demande confirmation |
| 3 | Voix locale ([ADR-0020](adr/0020-voix.md)) : 10a parler en maintenant un bouton ou Ctrl+Alt+N ; 10b lecture de la réponse ; 10c appel « Nexus », micro ouvert | écho de la synthèse dans le micro ; fausses détections du mot d'éveil ; mémoire du modèle |
| 4 | Regarder l'écran à la demande ([ADR-0022](adr/0022-regarder-l-ecran.md)) ; puis clavier et souris ([ADR-0023](adr/0023-clavier-et-souris.md)) : 11a gardes, 11b réglages, 11c tâche dans une application, 11d navigateur | injection de prompt via l'écran ; fenêtres élevées inaccessibles (UIPI) ; DPI et multi-écrans ; coût |
| 5 | Plans multi-étapes, routines, consolidation des préférences, identification vocale, installateur signé, sauvegarde | la voix n'authentifie pas ; signature de code (SmartScreen) |

## Phase 5 : proposition, à valider

Rien de cette section n'est décidé. Chaque étape aura son ADR, puis une PR par livraison. L'ordre met
d'abord ce qui protège les données, puis ce qui sert chaque jour.

12. **Sauvegarde.** Aujourd'hui, rien ne copie les bases, même avant une migration.
    - 12a : copie de chaque base avant une migration, puis une par jour, les 7 dernières étant gardées sur
      le PC ;
    - 12b : restaurer une copie depuis les paramètres généraux, PIN du profil redemandé.
    - Limite : un souvenir oublié reste dans les copies jusqu'à 7 jours, et une copie sur le même disque ne
      protège pas d'une panne du disque.
13. **Routines.** Une demande faite à heure fixe (« chaque matin, résume ma journée »), sur
    l'ordonnanceur des rappels.
    - 13a : créer, lister, suspendre et supprimer une routine, avec un plafond de dépense pour chacune ;
    - 13b : l'exécuter quand le profil est ouvert, sinon la signaler comme un rappel manqué.
    - Une routine n'agit jamais seule : ce qui demande un accord le demande toujours, et le clavier et la
      souris lui sont fermés.
14. **Tâches en plusieurs étapes.** NEXUS écrit son plan, le montre, puis coche chaque étape. Un modèle moins
    cher peut mener une étape délimitée ; ADR à rédiger, qui complète
    l'[ADR-0005](adr/0005-modele-et-effort.md).
15. **Écran des souvenirs.** Voir, corriger et oublier ce que NEXUS retient, avec sa provenance, puis lui faire
    regrouper les souvenirs en double (reporté par l'[ADR-0015](adr/0015-interface.md), D8).
16. **Installateur signé.** Sans signature, Windows affiche un avertissement à l'installation. Le certificat est
    payant : à décider seulement si NEXUS s'installe sur d'autres PC.
17. **Reconnaître qui parle.** Proposition : ne pas le faire. Il faudrait garder une empreinte vocale, donnée
    biométrique, pour un simple confort : la voix n'authentifie pas.

Questions à trancher avant de commencer :

- l'ordre ci-dessus convient-il, sauvegarde d'abord ?
- les copies restent-elles sur ce PC, ou aussi dans un dossier choisi (clé USB, autre disque) ?
- une routine peut-elle dépenser sans demander, sous son plafond ?
- abandonne-t-on l'identification vocale ?

## Questions ouvertes

Tranchées le 2026-12-17 :

- **Confidentialité entre profils** : séparation logique et PIN facultatif, sans chiffrement des
  bases ([ADR-0007](adr/0007-profils.md), [ADR-0010](adr/0010-modele-de-menace.md)).
- **Mode autonome** : les actions sensibles et critiques sont toujours confirmées ; deux niveaux
  d'autonomie, prudent et libre ([ADR-0009](adr/0009-politique-de-securite.md)).
- **Dépôt** : GitHub, `EnzoTurpin/Nexus`, public depuis le 2026-12-23 ; tickets préfixés `NEX-`.
- **Contrôle du PC** : accepté pour les deux profils, même s'il voit les fenêtres de l'autre
  ([ADR-0007](adr/0007-profils.md)).
- **Budget** : budget mensuel par profil, réglé dans ses paramètres
  ([ADR-0012](adr/0012-budget-par-profil.md)).
- **Consentement** : NEXUS est réservé à la famille, dont le consentement à l'envoi des
  conversations et des captures chez Anthropic est acquis ; pas d'écran de consentement.
- **Durée d'une conversation** : la même conversation continue tant que l'utilisateur n'en crée
  pas une nouvelle ; les plus longues sont compactées
  ([ADR-0011](adr/0011-conversation-continue-et-compaction.md)).
- **Choix du modèle** : NEXUS choisit lui-même le modèle selon la tâche. Claude Opus 5.5 reste le
  modèle de la conversation ; il peut confier une tâche délimitée (consolidation de la mémoire,
  routine, résumé) à Claude Sonnet 5.5 ou Claude Haiku 5.5 par un outil de délégation, dans une
  requête séparée qui ne touche pas à l'historique de la conversation. ADR à rédiger avec sa mise
  en œuvre, au plus tard en phase 5 ; il complétera l'[ADR-0005](adr/0005-modele-et-effort.md).
- **Écoute vocale** : micro toujours ouvert, en attente du mot d'éveil. La détection se fait en
  local ; aucun son ne quitte le PC ([ADR-0020](adr/0020-voix.md)).

Plus aucune question ouverte ne bloque la phase 1.
