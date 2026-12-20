//! Confirmation d'une action par l'utilisateur (ADR-0009).
//!
//! L'agent ne sait pas comment l'interface pose la question : il reçoit un [`Confirmer`] et
//! attend sa réponse. L'arrêt d'urgence annule l'attente.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use nexus_core::{Capability, RiskLevel};

/// Réponse attendue d'un [`Confirmer`].
pub type ConfirmFuture<'a> = Pin<Box<dyn Future<Output = ConfirmationAnswer> + Send + 'a>>;

/// Demande à l'utilisateur s'il autorise une action.
pub trait Confirmer: Send + Sync {
    /// Pose la question décrite par `request` et rend la réponse de l'utilisateur.
    fn confirm<'a>(&'a self, request: &'a ConfirmationRequest) -> ConfirmFuture<'a>;
}

/// Ce qu'un appel montre à l'utilisateur avant de s'exécuter : l'interface traduit l'action
/// en titre et affiche le détail en dessous.
#[derive(Clone, PartialEq, Eq)]
pub struct ConfirmationText {
    /// Clé i18n de l'action, fixe pour un outil (`tools.memory.remember`) : le texte affiché
    /// vient des fichiers de traduction de l'interface.
    pub action: &'static str,
    /// Données concernées, citées telles quelles.
    pub detail: String,
    /// Texte remplacé par l'action, s'il y en a un : l'interface l'affiche à part, pour qu'un
    /// nouveau texte ne puisse pas se faire passer pour l'ancien.
    pub replaced: Option<String>,
}

/// Action soumise à l'utilisateur.
#[derive(Clone, PartialEq, Eq)]
pub struct ConfirmationRequest {
    /// Nom de l'outil, tiré du registre.
    pub tool: &'static str,
    pub capability: Capability,
    pub risk: RiskLevel,
    /// Ce que l'action fera et les données concernées.
    pub text: ConfirmationText,
}

impl fmt::Debug for ConfirmationText {
    // Le détail cite des données personnelles : il ne doit pas finir dans un journal.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ConfirmationText")
            .field("action", &self.action)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for ConfirmationRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ConfirmationRequest")
            .field("tool", &self.tool)
            .field("capability", &self.capability)
            .field("risk", &self.risk)
            .field("text", &self.text)
            .finish()
    }
}

/// Réponse de l'utilisateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmationAnswer {
    Approved,
    Rejected,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_hide_detail_when_confirmation_request_debug_printed() {
        // Arrange
        let request = ConfirmationRequest {
            tool: "forget_memory",
            capability: Capability::Memory,
            risk: RiskLevel::Sensitive,
            text: ConfirmationText {
                action: "tools.memory.forget",
                detail: "Code du portail : 1234".to_owned(),
                replaced: None,
            },
        };

        // Act
        let printed = format!("{request:?}");

        // Assert
        assert!(!printed.contains("1234"));
        assert!(printed.contains("tools.memory.forget"));
    }
}
