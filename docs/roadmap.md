# Feuille de route

Chaque phase livre une application utilisable. Les crates Rust naissent avec la phase qui en a
besoin (voir [ADR-0001](adr/0001-workspace-tauri-react.md)).

| Phase | Contenu | Statut |
|---|---|---|
| 0 | Fondations | terminée |
| 1 | Cerveau, chat, profils, mémoire | à venir |
| 2 | Notes, tâches et rappels ; fichiers ; lancement d'applications | à venir |
| 3 | Voix locale | à venir |
| 4 | Vision de l'écran et contrôle du PC | à venir |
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
2. `nexus-storage` : une base SQLite par profil, migration v1 (conversations, messages, mémoire,
   audit, consommation), triggers qui interdisent la modification de l'historique et de l'audit.
3. `nexus-agent` : client du SDK `anthropic`, conversation append-only, registre d'outils, outil
   mémoire, boucle en streaming, suivi des coûts.
4. `src-tauri` : commandes de profil, d'envoi de message, de confirmation, d'annulation et de clé
   d'API ; arrêt d'urgence sur un raccourci global.
5. Interface : choix du profil, chat en streaming, boîte de confirmation, réglages.

## Phases 2 à 5

| Phase | Livrables | Risques |
|---|---|---|
| 2 | Notes, tâches et rappels (ordonnanceur persistant, rattrapage au démarrage, lancement avec Windows) ; fichiers (dossiers autorisés, chemins canonicalisés, jonctions refusées, corbeille) ; index des applications ; recherche web | notifications Windows invisibles tant que l'application n'est pas installée ; contournement de chemins ; coût des recherches |
| 3 | Chaîne vocale locale : micro, rééchantillonnage, détection de voix, Whisper, agent, synthèse phrase par phrase ; appui pour parler avant le mot d'éveil | build GPU (RTX 5070 Ti) ; écho de la synthèse dans le micro ; qualité du français ; une confirmation vocale peut être usurpée |
| 4 | Contrôle du PC : captures redimensionnées, clavier et souris via `SendInput`, UI Automation, surcouche exclue des captures | injection de prompt via l'écran ; fenêtres élevées inaccessibles (UIPI) ; DPI et multi-écrans ; coût |
| 5 | Plans multi-étapes, routines, consolidation des préférences, identification vocale, installateur signé, sauvegarde | la voix n'authentifie pas ; signature de code (SmartScreen) |

## Questions ouvertes

Tranchées le 2026-12-17 :

- **Confidentialité entre profils** : séparation logique et PIN facultatif, sans chiffrement des
  bases ([ADR-0007](adr/0007-profils.md), [ADR-0010](adr/0010-modele-de-menace.md)).
- **Mode autonome** : les actions sensibles et critiques sont toujours confirmées ; deux niveaux
  d'autonomie, prudent et libre ([ADR-0009](adr/0009-politique-de-securite.md)).
- **Dépôt** : GitHub privé, `EnzoTurpin/Nexus`.

À trancher avant la phase 1 :

1. **Contrôle du PC** : il voit toute la session, fenêtres de l'autre profil comprises. L'accepter,
   ou le réserver à un profil ?
2. **Budget** : plafond mensuel par profil ? modèle plus léger pour les tâches de fond ?
3. **Consentement** : conversations et captures partent chez Anthropic. Quel accord recueillir,
   et pour quel profil ?
4. **Durée d'une conversation** : une par session, ou une nouvelle après une période d'inactivité ?
5. **Projet** : préfixe des tickets.

Pour plus tard : micro toujours ouvert pour le mot d'éveil, ou appui pour parler (phase 3) ?
