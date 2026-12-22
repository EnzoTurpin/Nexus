//! Erreurs de l'agent.
//!
//! Aucune variante ne garde le texte d'une erreur du SDK ou de serde : en 0.2.0, ces textes
//! peuvent citer la réponse de l'API, donc le contenu d'une conversation (CLAUDE.md, sécurité).

use nexus_storage::StorageError;

/// Erreur d'un tour de conversation.
#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    // Erreurs métier : l'interface les explique à l'utilisateur.
    /// Le message à envoyer est vide.
    #[error("le message est vide")]
    EmptyMessage,
    /// Le budget mensuel est atteint (ADR-0012).
    #[error("le budget mensuel est atteint")]
    BudgetExhausted,
    /// La clé d'API est refusée ou mal formée.
    #[error("la clé d'API est invalide")]
    InvalidApiKey,
    /// Le compte de l'API n'a plus de crédit.
    #[error("le crédit de l'API est épuisé")]
    CreditExhausted,
    /// Trop de requêtes : l'API demande d'attendre.
    #[error("l'API limite le débit des requêtes")]
    RateLimited,
    /// L'API est surchargée ou indisponible.
    #[error("l'API est surchargée")]
    Overloaded,

    // Erreurs système.
    /// L'API a répondu par une autre erreur.
    #[error("l'API a répondu par l'erreur HTTP {status}")]
    Api {
        /// Code HTTP de la réponse.
        status: u16,
    },
    /// La connexion à l'API a échoué.
    #[error("la connexion à l'API a échoué")]
    Network,
    /// L'API n'a pas répondu à temps.
    #[error("l'API n'a pas répondu à temps")]
    Timeout,
    /// La réponse de l'API est illisible ou inattendue.
    #[error("la réponse de l'API est inattendue")]
    InvalidResponse,
    /// Un message enregistré ne se relit pas.
    #[error("l'historique enregistré est illisible")]
    CorruptHistory,
    /// Deux outils portent le même nom.
    #[error("deux outils portent le même nom")]
    DuplicateTool,
    /// Un message ne se convertit pas en JSON.
    #[error("un message ne se convertit pas en JSON")]
    Encoding,
    /// Le stockage du profil a échoué.
    #[error("le stockage du profil a échoué")]
    Storage(#[from] StorageError),
    /// Le système ne donne pas la liste des applications, ou n'en ouvre pas une.
    #[error("les applications du PC sont indisponibles")]
    Applications,
    /// La lecture du disque s'est interrompue.
    #[error("les fichiers du PC sont indisponibles")]
    Files,
    /// Le stockage du profil n'est plus accessible (tâche interrompue ou verrou empoisonné).
    #[error("le stockage du profil est inaccessible")]
    StoreUnavailable,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_state_only_the_status_when_api_error_displayed() {
        // Arrange
        let error = AgentError::Api { status: 418 };

        // Act
        let text = error.to_string();

        // Assert
        assert_eq!(text, "l'API a répondu par l'erreur HTTP 418");
    }
}
