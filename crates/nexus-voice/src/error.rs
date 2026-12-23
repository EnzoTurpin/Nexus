//! Erreurs de la voix. Aucune ne cite de chemin ni de contenu.

/// Échec de la voix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum VoiceError {
    /// Aucun micro, ou micro débranché, occupé ou illisible.
    #[error("micro indisponible")]
    Microphone,
    /// Les réglages de confidentialité de Windows refusent le micro à NEXUS.
    #[error("micro refusé par Windows")]
    MicrophoneDenied,
    /// Un modèle manque, ou son empreinte a changé : il faut le télécharger de nouveau.
    #[error("modèle de voix absent ou modifié")]
    ModelsMissing,
    /// Le modèle ne se charge pas ou ne rend rien.
    #[error("reconnaissance de la parole en échec")]
    Recognition,
    /// Aucune sortie de son, ou sortie débranchée ou occupée.
    #[error("haut-parleur indisponible")]
    Loudspeaker,
    /// Le modèle de la parole ne se charge pas ou ne rend aucun son.
    #[error("synthèse de la parole en échec")]
    Synthesis,
    /// Téléchargement coupé, ou fichier reçu différent de celui attendu.
    #[error("téléchargement des modèles en échec")]
    Download,
    /// Écriture impossible, par exemple faute de place.
    #[error("modèles impossibles à enregistrer")]
    Disk,
    /// Téléchargement arrêté par l'utilisateur.
    #[error("téléchargement arrêté")]
    Cancelled,
}
