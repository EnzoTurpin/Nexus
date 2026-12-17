# ADR-0008 : Stockage de la clé d'API

**Date** : 2026-12-16  
**Statut** : Proposé

## Contexte

NEXUS appelle l'API Claude avec une clé qui donne accès au compte de facturation. Elle ne doit
apparaître ni dans le code, ni dans les journaux, ni dans l'interface, ni dans un fichier en clair.

## Décision

- La clé est stockée dans le Gestionnaire d'identifiants Windows, via `keyring-core` et
  `windows-native-keyring-store` (voie recommandée par `keyring` v4).
- Seul le cœur Rust la lit. L'interface peut l'enregistrer ou savoir si elle existe, jamais
  l'afficher ni la recevoir.
- Elle n'est jamais journalisée, même partiellement.
- En développement uniquement, la variable `ANTHROPIC_API_KEY` peut la remplacer (voir
  `.env.example`).

## Conséquences

- La clé est protégée par la session Windows, comme les autres identifiants de l'utilisateur.
- Les deux profils partagent la même clé, donc le même compte de facturation.
- Changer de clé passe par les réglages de NEXUS.
