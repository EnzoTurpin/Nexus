# ADR-0007 : Profils sur une même session Windows

**Date** : 2026-12-17  
**Statut** : Accepté

## Contexte

Deux personnes, Melvyn et Maman, utilisent NEXUS sur le même compte Windows. Chacune a ses
conversations, sa mémoire, ses préférences et son niveau d'autonomie. Le niveau de confidentialité
attendu entre les deux profils est familial : éviter qu'on lise ou modifie le profil de l'autre par
mégarde, sans viser à résister à quelqu'un qui fouille les fichiers ([ADR-0010](0010-modele-de-menace.md)).

## Décision

- Séparation logique : une base par profil ([ADR-0006](0006-stockage-sqlite-par-profil.md)), un
  profil actif à la fois.
- Chaque profil peut avoir un code PIN, facultatif mais proposé à la création du profil :
  - stocké haché avec Argon2id, jamais en clair ni journalisé ;
  - demandé pour ouvrir le profil, et de nouveau pour changer ses réglages de sécurité (niveau
    d'autonomie, capacités consenties, applications pilotables, plafond de dépense) ;
  - après cinq erreurs, un délai croissant s'impose avant le prochain essai ;
  - un PIN oublié se réinitialise depuis l'autre profil ou par une réinstallation, sans perte de
    données, puisque les bases ne sont pas chiffrées.
- Aucune donnée de profil dans le stockage de la WebView (localStorage, IndexedDB), partagé entre
  les profils par WebView2 : tout passe par le cœur Rust.
- Les bases ne sont pas chiffrées. Les limites sont expliquées aux deux utilisateurs :
  - les fichiers d'un profil restent lisibles par l'autre, puisque le compte Windows est le même ;
  - le contrôle du PC (phase 4) voit tout le bureau, fenêtres de l'autre profil comprises.

## Conséquences

- Mise en œuvre simple, sans comptes Windows supplémentaires ni chiffrement à gérer.
- Le PIN empêche d'ouvrir le profil de l'autre ou de passer son autonomie en mode libre, pas une
  lecture délibérée des fichiers.
- Un PIN oublié ne fait rien perdre.
- Une confidentialité stricte exigerait un nouvel ADR : chiffrement SQLCipher avec une clé tirée du
  PIN (PIN obligatoire, données perdues avec lui), ou comptes Windows séparés.

## Amendement du 2026-12-20

Précisé par l'[ADR-0014](0014-session-et-contrat-ipc.md) :

- Tout le monde peut créer un profil, avec ou sans PIN, y compris quand un profil existe déjà.
- Le PIN du profil actif est redemandé pour changer ses réglages, son PIN ou la clé d'API, et pour
  réinitialiser le PIN de l'autre profil. On ne réinitialise jamais son propre PIN.
