# ADR-0008 : Stockage de la clé d'API

**Date** : 2026-12-17  
**Statut** : Accepté

## Contexte

NEXUS appelle l'API Claude avec une clé qui donne accès au compte de facturation. Elle ne doit
apparaître ni dans le code, ni dans les journaux, ni dans l'interface, ni dans un fichier en clair.
Tout programme de la session peut lire les variables d'environnement de NEXUS et en poser avant son
lancement ([ADR-0010](0010-modele-de-menace.md)).

## Décision

- La clé est stockée dans le Gestionnaire d'identifiants Windows, via `keyring-core` et
  `windows-native-keyring-store` (voie recommandée par `keyring` v4).
- Seul le cœur Rust la lit. L'interface peut l'enregistrer, la remplacer, la supprimer ou savoir si
  elle existe, jamais l'afficher ni la recevoir : aucune commande IPC ne renvoie la clé, et un test
  le vérifie pour chaque commande qui y touche.
- En mémoire, elle est gardée dans un `SecretString` du crate `secrecy`, effacé à sa libération. Les
  types qui la contiennent n'implémentent pas `Debug` en clair.
- Elle n'est jamais journalisée, même partiellement, ni envoyée ailleurs qu'à l'API Anthropic.
- La variable `ANTHROPIC_API_KEY` n'est lue que dans une compilation de développement
  (`#[cfg(debug_assertions)]`) : le code qui la lit n'existe pas dans la version installée, qu'un
  autre programme ne peut donc pas faire changer de clé.

## Conséquences

- La clé est protégée par la session Windows, comme les autres identifiants de l'utilisateur.
- Les deux profils partagent la même clé, donc le même compte de facturation.
- Changer de clé passe par les paramètres généraux de NEXUS, sans PIN (amendement de
  l'[ADR-0014](0014-session-et-contrat-ipc.md) du 2026-12-21).
- Nouvelle dépendance en phase 1 : `secrecy`.
- Mise en œuvre à l'étape 4b (2026-12-20) : `keyring-core` 1.1.0 et
  `windows-native-keyring-store` 1.1.0, service `NEXUS`, utilisateur `anthropic-api-key`, dans le
  crate `nexus-session`.
