# ADR-0001 : Workspace Cargo, Tauri 2 et React/TypeScript

**Date** : 2026-12-16  
**Statut** : Proposé

## Contexte

NEXUS est une application de bureau Windows écrite en Rust, avec une interface riche (chat,
confirmations, réglages, retour vocal). Le code métier (politique de sécurité, historique des
conversations, mémoire) doit se tester vite et sans Windows, alors que l'application elle-même
dépend de Tauri, de WebView2 et des API Windows.

## Décision

- Projet Tauri 2 standard à la racine : interface React/TypeScript dans `src/`, application dans
  `src-tauri/` (crate `nexus`), conformément à l'arborescence de CLAUDE.md.
- Bibliothèques Rust dans `crates/`, regroupées dans un workspace Cargo virtuel (`resolver = "3"`,
  édition 2024), avec versions et lints communs.
- Chaque crate naît avec la phase qui en a besoin : `nexus-core` en phase 0, `nexus-storage` et
  `nexus-agent` en phase 1, `nexus-windows` en phases 2 et 4, `nexus-voice` en phase 3.
- Sens des dépendances : `src-tauri` → `nexus-agent` → `nexus-storage` → `nexus-core` ;
  `nexus-windows` et `nexus-voice` implémentent des traits définis dans `nexus-core`.
- `nexus-core` ne fait aucune entrée-sortie : profils, politique de risque, horloge, traits des ports.
- Rust figé par `rust-toolchain.toml` (1.100.1) ; version minimale déclarée 1.94.1, celle du SDK
  `anthropic`.

## Conséquences

- Les règles métier se testent en millisecondes ; modifier la boucle d'agent ne recompile pas le
  stockage.
- La CLI Tauri et la documentation officielle s'appliquent sans adaptation.
- Plus de fichiers `Cargo.toml` à maintenir, compensé par `[workspace.dependencies]`.
- Le build de `src-tauri` exige que l'interface soit compilée (`dist/`) : la CI construit
  l'interface avant de lancer Cargo.
