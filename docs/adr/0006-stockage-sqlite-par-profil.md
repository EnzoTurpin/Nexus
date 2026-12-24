# ADR-0006 : Une base SQLite par profil

**Date** : 2026-12-16  
**Statut** : Accepté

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

## Amendement du 2026-12-24 (proposé)

- Avant une migration, la base est copiée à côté d'elle (`melvyn.sqlite.avant-migration`), journal WAL
  compris. Si la copie échoue, la migration n'a pas lieu et la base reste telle quelle.
- Les migrations d'une même mise à jour passent toutes ou aucune : une base ne s'arrête jamais à
  mi-chemin, et sa bonne copie n'est pas remplacée par un état abîmé.
- Une seule copie par base, effacée après sept jours. NEXUS trie les copies au lancement puis toutes les
  heures, sans demander de PIN, celles des profils fermés comprises ; éteint, il ne le fait qu'au
  lancement suivant. D'ici là, un souvenir oublié existe encore dans la copie, qui n'est pas plus
  protégée que la base elle-même.

Retour en arrière, à la main. Il n'est possible que tant que les copies existent : sept jours après la
première ouverture de chaque base par la nouvelle version. **Ce qui a été écrit depuis est perdu.** Chaque
base se traite à part : le registre (`profiles.sqlite`), puis chaque profil.

1. Quitter NEXUS depuis son icône près de l'horloge ; fermer la fenêtre ne suffit pas.
2. Copier tout le dossier de données ailleurs, et ne rien effacer avant la fin.
3. Si le registre a été migré et n'a plus de copie, s'arrêter là : l'ancienne version ne démarrerait pas.
4. Pour chaque base qui a une copie datée du jour de la mise à jour **ou après** : déplacer la base et ses
   fichiers `-wal` et `-shm` dans un autre dossier, puis renommer la copie sans `.avant-migration`.
5. Une base sans copie récente et jamais ouverte depuis la mise à jour n'a pas changé : la laisser. Ouverte
   depuis, elle a pu être migrée et sa copie effacée : l'ancienne version la refusera, sans l'abîmer.
6. Réinstaller la version précédente, puis vérifier chaque profil.
