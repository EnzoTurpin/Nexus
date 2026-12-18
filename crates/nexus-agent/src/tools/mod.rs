//! Outils que Claude peut appeler, et leur registre (ADR-0009).
//!
//! Un outil déclare son risque et la capacité qu'il exerce : la politique de `nexus-core` en
//! déduit s'il s'exécute, demande une confirmation ou est refusé. Son entrée est validée avant
//! la politique et la confirmation, pour que l'utilisateur confirme ce qui sera vraiment exécuté.

use std::future::Future;
use std::pin::Pin;

use jiff::Timestamp;
use nexus_core::{Capability, RiskLevel};
use serde_json::Value;

use crate::error::AgentError;
use crate::store::SharedStore;

mod memory;
pub(crate) mod registry;

/// Futur renvoyé par un outil : mis en boîte pour que le trait reste utilisable en `dyn`.
pub(crate) type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Ce dont un outil a besoin pour s'exécuter.
pub(crate) struct ToolContext {
    pub(crate) store: SharedStore,
    pub(crate) now: Timestamp,
}

/// Échec d'un outil. Le texte renvoyé à Claude est une constante : jamais le détail d'une erreur.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ToolError {
    /// L'entrée ne respecte pas le contrat de l'outil ; la raison est renvoyée à Claude.
    #[error("entrée invalide : {0}")]
    InvalidInput(&'static str),
    /// L'élément visé n'existe pas.
    #[error("élément introuvable")]
    NotFound,
    /// L'outil a échoué pour une raison système.
    #[error("échec de l'outil")]
    Failed(#[from] AgentError),
}

impl ToolError {
    /// Texte du résultat d'erreur renvoyé à Claude.
    pub(crate) fn message_for_model(&self) -> String {
        match self {
            Self::InvalidInput(reason) => format!("Entrée invalide : {reason}"),
            Self::NotFound => "Élément introuvable.".to_owned(),
            Self::Failed(_) => "L'outil a échoué. Réessaie plus tard.".to_owned(),
        }
    }
}

/// Outil appelable par Claude.
pub(crate) trait Tool: Send + Sync {
    /// Nom envoyé à l'API, unique dans le registre.
    fn name(&self) -> &'static str;
    /// Description destinée à Claude.
    fn description(&self) -> &'static str;
    /// Schéma JSON de l'entrée, compatible avec `strict: true`.
    fn input_schema(&self) -> Value;
    fn risk(&self) -> RiskLevel;
    fn capability(&self) -> Capability;
    /// Valide l'entrée et prépare l'appel, sans rien exécuter.
    fn prepare(&self, input: &Value) -> Result<Box<dyn PreparedCall>, ToolError>;
}

/// Appel validé, prêt à être confirmé puis exécuté.
pub(crate) trait PreparedCall: Send + Sync {
    /// Phrase montrée à l'utilisateur quand l'appel demande sa confirmation.
    fn summary<'a>(&'a self, context: &'a ToolContext) -> BoxFuture<'a, Result<String, ToolError>>;
    /// Exécute l'appel et rend le texte renvoyé à Claude.
    fn execute<'a>(
        self: Box<Self>,
        context: &'a ToolContext,
    ) -> BoxFuture<'a, Result<String, ToolError>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_give_reason_to_model_when_input_invalid() {
        // Arrange
        let error = ToolError::InvalidInput("le contenu est vide");

        // Act
        let message = error.message_for_model();

        // Assert
        assert_eq!(message, "Entrée invalide : le contenu est vide");
    }

    #[test]
    fn should_hide_system_detail_from_model_when_tool_failed() {
        // Arrange
        let error = ToolError::Failed(AgentError::StoreUnavailable);

        // Act
        let message = error.message_for_model();

        // Assert
        assert_eq!(message, "L'outil a échoué. Réessaie plus tard.");
    }
}
