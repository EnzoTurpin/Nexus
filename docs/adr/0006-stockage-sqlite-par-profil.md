# ADR-0006 : Une base SQLite par profil

**Date** : 2026-12-16  
**Statut** : Proposé

## Contexte

NEXUS stocke localement les conversations, la mémoire à long terme, les notes, tâches et rappels,
le journal d'audit et la consommation, séparément pour chaque profil. Il faut une recherche plein
texte en français (accents compris), des migrations de schéma et des tests rapides.

## Décision

- Une base SQLite par profil, dans le dossier de données de l'application, via `rusqlite` avec la
  feature `bundled` (version mineure épinglée : le crate publie souvent des versions cassantes).
- Mode WAL ; recherche plein texte FTS5 avec `unicode61 remove_diacritics 2`, pour qu'une recherche
  « tache » trouve « tâche ».
- Migrations numérotées, suivies par `PRAGMA user_version`.
- Accès depuis le code asynchrone via `spawn_blocking`.
- Pas de trait de stockage : les tests utilisent une vraie base SQLite en mémoire, plus fidèle
  qu'une simulation.

## Conséquences

- Un profil se sauvegarde, se déplace ou se supprime en un fichier.
- Aucune requête ne peut mélanger les données de deux profils.
- Les bases ne sont pas chiffrées : voir [ADR-0007](0007-profils.md).
