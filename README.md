# NEXUS

NEXUS est un assistant personnel pour Windows, dans l'esprit de JARVIS. Il converse en français, à
l'écrit comme à la voix, gère notes, tâches et rappels, retient les préférences de chacun et, à
terme, pilote le PC (applications, fichiers, souris et clavier) en demandant confirmation avant
toute action sensible. Plusieurs profils indépendants partagent la même session Windows. Le raisonnement passe par l'API Claude ; la voix est traitée en local. L'application est
écrite en Rust avec Tauri 2, l'interface en React et TypeScript.

NEXUS sait aujourd'hui tenir une conversation, se souvenir, gérer notes, tâches et rappels, ouvrir des
applications, lire et ranger les fichiers des dossiers autorisés, chercher sur le web, écouter et
répondre à voix haute, regarder l'écran quand on le lui demande, et mener une tâche au clavier et à la
souris dans une application choisie. Dans Chrome et Edge, il demande un accord pour chaque site.
Il montre le plan d'une longue demande, lance des routines à heure fixe et sauvegarde les profils chaque jour. Suite : voir la [feuille de route](docs/roadmap.md).

## Prérequis

- Windows 11 x64, avec WebView2 (présent par défaut).
- [rustup](https://rustup.rs) : la version de Rust (1.100.1) est fixée par `rust-toolchain.toml`.
- Visual Studio Build Tools 2022, charge de travail « Développement Desktop en C++ ».
- Node.js 24.15 ou plus récent, avec npm.
- Outils de vérification : `cargo install cargo-deny cargo-llvm-cov --locked`.

Le **Contrôle intelligent des applications** de Windows (Sécurité Windows > Contrôle des
applications et du navigateur) bloque tout programme compilé localement, y compris les scripts de
build de Cargo. Il doit être désactivé sur une machine de développement.

## Installation et lancement en local

```powershell
git clone <url-du-depot> nexus
cd nexus
rustup toolchain install
npm ci
npm run app:dev
```

`npm run app:dev` démarre NEXUS en développement, avec rechargement à chaud de l'interface. Cette
version utilise l'identifiant `local.nexus.assistant.dev` : ses données et ses journaux restent
séparés de ceux de la version installée.

| Commande | Rôle |
|---|---|
| `npm run app:build` | Installateur NSIS dans `target/release/bundle/nsis/`, sans les chemins de la machine de build |
| `npm run lint` / `npm run typecheck` / `npm run format:check` | Contrôles de l'interface |
| `npm test` / `npm run test:coverage` | Tests de l'interface (Vitest) |
| `npm run check:size` | Aucun fichier source au-delà de 500 lignes |
| `cargo fmt --all --check` | Formatage Rust |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lint Rust |
| `cargo test --workspace` | Tests Rust |
| `cargo llvm-cov --workspace --exclude nexus --exclude nexus-windows --fail-under-lines 80` | Couverture des crates métier |
| `cargo deny check` | Failles, licences et provenance des dépendances Rust |

## Variables d'environnement

NEXUS ne lit pas de fichier `.env` : les variables se définissent dans le terminal avant le
lancement, par exemple `$env:RUST_LOG = "nexus=debug"` sous PowerShell. `.env.example` les
documente.

| Variable | Défaut | Rôle |
|---|---|---|
| `RUST_LOG` | `warn,nexus=info` | Filtre des journaux, syntaxe `tracing`, lu en développement seulement : la version installée l'ignore. Une valeur vide est ignorée ; une valeur invalide est signalée dans le journal et remplacée par le défaut. |
| `ANTHROPIC_API_KEY` | aucun | En développement seulement, quand aucune clé n'est enregistrée. En usage normal, la clé est lue dans le Gestionnaire d'identifiants Windows (service `NEXUS`). |

## Arrêt d'urgence

**Ctrl+Alt+Échap**, où que soit le focus, ou l'élément « Arrêt d'urgence » du menu de l'icône de
notification : NEXUS annule le tour en cours, ses demandes de confirmation et une compaction en
cours. Si une autre application a déjà pris le raccourci, le journal le signale et le menu
n'annonce plus que « Arrêt d'urgence », qui reste disponible.

## Journaux

Les journaux sont écrits dans `%LOCALAPPDATA%\local.nexus.assistant\logs\`, un fichier par jour,
conservés 14 jours.

## Structure du projet

```text
.
├── crates/
│   ├── nexus-core/     règles métier sans entrée-sortie : profils, politique, budget, PIN
│   ├── nexus-documents/  texte des PDF et des documents Word
│   ├── nexus-storage/  stockage SQLite : registre des profils, une base par profil
│   ├── nexus-agent/    agent Claude : conversation, outils, mémoire, budget, compaction
│   └── nexus-session/  session du profil actif, confirmations, clé d'API, contrat IPC
├── src-tauri/        application de bureau : fenêtre, zone de notification, arrêt d'urgence,
│                     journaux, commandes IPC
├── src/              interface React
│   ├── app/          état global et choix de l'écran
│   ├── components/   composants partagés
│   ├── constants/    noms et valeurs du contrat IPC
│   ├── hooks/        état React
│   ├── i18n/         textes de l'interface, en français
│   ├── services/     seul point d'appel au cœur Rust (ipc/call.ts), un service par domaine
│   ├── styles/
│   └── types/
├── tests/unit/       tests de l'interface
├── scripts/          outils de CI
├── docs/             feuille de route et décisions d'architecture (adr/)
└── .github/          CI, modèles d'issues et de pull requests, Dependabot
```

La crate `nexus-voice` écoute et parle en local
([ADR-0020](docs/adr/0020-voix.md)).

## Contribuer

Les règles complètes sont dans [CLAUDE.md](CLAUDE.md). L'essentiel :

- une branche par sujet, nommée `<type>/<ticket>-<description-courte>` ;
- des commits au format Conventional Commits, description en français ;
- avant une pull request : `git pull --rebase origin main`, puis toutes les commandes de contrôle
  ci-dessus au vert ;
- toute décision structurante passe par un ADR dans `docs/adr/`, au statut « Proposé » tant qu'il
  n'est pas validé.

## Licence

Le code est public pour consultation, tous droits réservés. Aucune licence d'utilisation, de copie ou de distribution
n'est accordée.
