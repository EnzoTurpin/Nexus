# ADR-0007 : Profils sur une même session Windows

**Date** : 2026-12-16  
**Statut** : Proposé

## Contexte

Deux personnes, Melvyn et Maman, utilisent NEXUS sur le même compte Windows. Chacune a ses
conversations, sa mémoire, ses préférences et son niveau d'autonomie.

## Décision

- Séparation logique : une base par profil ([ADR-0006](0006-stockage-sqlite-par-profil.md)), un
  profil actif à la fois.
- Changement de profil protégé par un code PIN facultatif, stocké haché avec Argon2id.
- Aucune donnée de profil dans le stockage de la WebView (localStorage, IndexedDB), partagé entre
  les profils par WebView2 : tout passe par le cœur Rust.
- Les limites sont documentées pour les deux utilisateurs :
  - les fichiers d'un profil restent lisibles par l'autre, puisque le compte Windows est le même ;
  - le contrôle du PC (phase 4) voit tout le bureau, fenêtres de l'autre profil comprises.

## Conséquences

- Mise en œuvre simple, sans comptes Windows supplémentaires.
- Le PIN empêche un changement de profil par mégarde, pas une lecture délibérée des fichiers.
- Si une confidentialité stricte est exigée, il faudra chiffrer les bases (SQLCipher, clé dérivée
  du PIN) ou utiliser des comptes Windows séparés. Question ouverte, à trancher avant la phase 1.
