# ADR-0013 : Registre des profils

**Date** : 2026-12-17  
**Statut** : Accepté

## Contexte

L'[ADR-0006](0006-stockage-sqlite-par-profil.md) prévoit une base SQLite par profil. Mais avant
d'ouvrir la base d'un profil, NEXUS doit lister les profils, vérifier le PIN et connaître les
réglages de sécurité ([ADR-0007](0007-profils.md)). Un PIN oublié se réinitialise aussi depuis
l'autre profil. Ces données ne peuvent donc pas vivre seulement dans la base qu'elles protègent.

## Décision

- Une base commune, `profiles.sqlite`, à la racine du dossier de données de l'application. Les
  bases des profils sont rangées à part, dans `profiles/<identifiant>.sqlite` : aucun identifiant
  de profil ne peut entrer en collision avec le registre.
- Le registre contient, pour chaque profil : identifiant, nom affiché, autonomie, capacités
  consenties (bits figés), budget mensuel en micro-dollars, hash du PIN (chaîne PHC Argon2id,
  `NULL` sans PIN), nombre d'échecs consécutifs et instant du dernier échec.
- Sa table est modifiable, puisque les réglages changent. Ses migrations suivent
  `PRAGMA user_version`, comme les bases des profils.
- Le PIN, de 4 à 8 chiffres, est haché et vérifié dans `nexus-storage` : en clair, il ne traverse
  que les fonctions qui le posent et le vérifient. Il n'est jamais stocké ni journalisé.
- Une vérification réussie du PIN, ou un profil sans PIN, rend une preuve de déverrouillage que
  seul le registre fabrique. Ouvrir la base d'un profil, changer ses réglages, poser ou retirer
  son PIN l'exigent : le compilateur refuse un appel qui l'oublie.
- Réinitialiser le PIN d'un autre profil exige la preuve de déverrouillage de celui qui le fait,
  donc son propre PIN s'il en a un. Chaque réinitialisation est consignée, en ajout seul (qui,
  quand), et le propriétaire la retrouve dans ses réglages.
- La consommation, l'audit et les alertes de budget restent dans la base du profil
  ([ADR-0012](0012-budget-par-profil.md)).

## Conséquences

- Un profil, ce sont sa base et sa ligne dans le registre : le supprimer touche les deux.
- Si le registre est perdu, les conversations restent intactes, mais les réglages et le PIN sont à
  refaire.
- Le nom affiché est stocké en clair, comme toutes les données des profils
  ([ADR-0010](0010-modele-de-menace.md)).
- Réinitialiser le PIN de l'autre reste possible (ADR-0007), mais plus en silence : la parade
  contre « l'autre profil, par curiosité » de l'[ADR-0010](0010-modele-de-menace.md) repose sur
  cette trace.
- Le hash d'un PIN de 4 chiffres se casse hors ligne en quelques minutes par qui lit le
  registre : l'interface déconseille de reprendre le code d'une carte ou d'un téléphone.
- Complète l'ADR-0006 sans le remplacer.
