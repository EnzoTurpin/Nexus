# Changelog

Les évolutions notables de NEXUS sont consignées ici, au format
[Keep a Changelog](https://keepachangelog.com/fr/1.1.0/). Les versions suivent
[SemVer](https://semver.org/lang/fr/).

## [Unreleased]

### Added
- Fenêtre principale qui affiche la version de NEXUS, lue auprès du cœur Rust.
- Icône dans la zone de notification, avec les actions « Ouvrir NEXUS » et « Quitter ». Fermer la
  fenêtre la masque sans quitter l'application.
- Instance unique : relancer NEXUS ramène la fenêtre existante au premier plan.
- Journaux quotidiens dans le dossier de l'application, conservés 14 jours.
- Installateur NSIS pour l'utilisateur courant, en français.
- Stockage local, pas encore relié à l'interface : registre des profils avec PIN haché
  (Argon2id) et verrouillage après des erreurs répétées ; une base SQLite par profil avec
  historique des conversations en ajout seul, compaction, mémoire à long terme cherchable sans
  accents, journal d'audit et suivi de la consommation.
- Règles du cœur, pas encore reliées à l'interface : décision d'exécuter, de confirmer ou de
  refuser une action selon son risque, l'autonomie du profil et ses capacités consenties ; profils
  et leur identifiant ; verrouillage après des erreurs de PIN ; budget mensuel par profil.

### Security
- En production, `RUST_LOG` est ignorée et le message d'une panique n'est pas journalisé.
- Politique de sécurité du contenu complétée (`object-src`, `frame-src`, `base-uri`,
  `form-action`).
- L'installateur ne contient plus les chemins de la machine qui l'a compilé.
