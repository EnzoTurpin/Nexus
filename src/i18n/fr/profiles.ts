/** Choix, création et déverrouillage des profils. */
export const profiles = {
  "profiles.screen.title": "Qui utilise NEXUS ?",
  "profiles.screen.subtitle":
    "Choisis ton profil. Conversations et mémoire restent séparées pour chacun.",
  "profiles.screen.sharedFiles":
    "Les fichiers de Windows restent communs : seules les données de NEXUS sont séparées.",
  "profiles.card.withPin": "Protégé par un code PIN",
  "profiles.card.withoutPin": "Sans code PIN",
  "profiles.card.continue": "Continuer en tant que {name}",
  "profiles.card.pinLabel": "Code PIN de {name}",
  "profiles.card.unlock": "Valider",
  "profiles.card.unlocking": "Vérification…",
  "profiles.card.lockedButton": "Réessayer dans {seconds} s",
  "profiles.create.open": "Créer un profil",
  "profiles.screen.settings": "Paramètres",
  "profiles.create.title": "Nouveau profil",
  "profiles.create.firstTitle": "Crée ton profil",
  "profiles.create.nameLabel": "Prénom ou nom affiché",
  "profiles.create.nameError": "Indique un nom de 1 à 40 caractères.",
  "profiles.create.pinLabel": "Code PIN (facultatif)",
  "profiles.create.pinHint":
    "4 à 8 chiffres. Évite le code de ta carte bancaire ou de ton téléphone : choisis un code propre à NEXUS.",
  "profiles.create.pinConfirmLabel": "Confirme le code PIN",
  "profiles.create.pinMismatch": "Les deux codes PIN ne sont pas identiques.",
  "profiles.create.submit": "Créer le profil",
  "profiles.create.submitting": "Création…",
  "profiles.create.cancel": "Annuler",
} as const;
