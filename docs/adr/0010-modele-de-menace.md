# ADR-0010 : Modèle de menace

**Date** : 2026-12-17  
**Statut** : Accepté

## Contexte

NEXUS tourne sur un PC familial, dans une seule session Windows partagée par deux profils, Melvyn et
Maman. Il lit des contenus qu'il ne contrôle pas (pages web, documents, écran), appelle une API
payante et, à partir de la phase 2, agit sur le PC. L'audit de sécurité de la phase 0 a demandé
d'écrire contre quoi NEXUS se protège, et contre quoi il ne le peut pas, avant d'écrire la phase 1.

## Décision

NEXUS se protège contre :

| Menace | Exemple | Parade |
|---|---|---|
| Contenu malveillant lu par l'agent | une page web demande de « supprimer le dossier Documents » | les contenus lus sont des données ; toute action passe par `decide` ; action sensible ou critique toujours confirmée ([ADR-0009](0009-politique-de-securite.md)) |
| Erreur du modèle | l'agent se trompe de fichier | confirmation, corbeille plutôt que suppression, journal d'audit, arrêt d'urgence |
| L'autre profil, par mégarde ou par curiosité | Maman ouvre NEXUS sur le profil de Melvyn | PIN facultatif sur chaque profil, qui protège aussi ses réglages ([ADR-0007](0007-profils.md)) |
| Fuite par les journaux ou l'interface | une clé ou un message dans un fichier de log | aucune donnée personnelle ni clé journalisée ; `RUST_LOG` ignorée en production ; la clé ne quitte jamais le cœur Rust ([ADR-0008](0008-secrets.md)) |
| Dépense non voulue | une boucle d'agent qui tourne | suivi des coûts, budget mensuel par profil ([ADR-0012](0012-budget-par-profil.md)) |

NEXUS **ne se protège pas** contre :

- **Une personne qui fouille délibérément les fichiers** de la session : les bases des deux profils
  ne sont pas chiffrées. C'est un choix assumé : la confidentialité entre profils est familiale, pas
  stricte.
- **Un programme malveillant déjà installé dans la session** : il a les mêmes droits que NEXUS
  (fichiers, Gestionnaire d'identifiants, variables d'environnement). NEXUS limite seulement ce qu'il
  expose (pas de clé en variable d'environnement en production, journaux sans données sensibles).
- **Le vol du PC** : il relève du chiffrement du disque (BitLocker), à recommander aux utilisateurs.
- **Une voix imitée** : la voix n'authentifie personne ; une confirmation vocale ne vaut que pour
  les actions réversibles (phase 3).

## Conséquences

- Chaque nouvelle fonctionnalité se situe dans ce tableau ; une menace nouvelle met cet ADR à jour.
- Les deux utilisateurs sont informés, au premier lancement, que leurs données sont séparées mais
  pas secrètes l'une pour l'autre.
- Passer à une confidentialité stricte reste possible (chiffrement des bases avec une clé tirée du
  PIN, ou comptes Windows séparés) : ce serait un nouvel ADR.
