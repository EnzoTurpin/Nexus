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

/// Action soumise à l'utilisateur.
#[derive(Clone, PartialEq, Eq)]
pub struct ConfirmationRequest {
    /// Nom de l'outil, tiré du registre.
    pub tool: &'static str,
    pub capability: Capability,
    pub risk: RiskLevel,
    /// Ce que l'action fera, en français, avec les données concernées.
    pub summary: String,
}

impl fmt::Debug for ConfirmationRequest {
    // Le résumé cite des données personnelles : il ne doit pas finir dans un journal.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ConfirmationRequest")
            .field("tool", &self.tool)
            .field("capability", &self.capability)
            .field("risk", &self.risk)
            .finish_non_exhaustive()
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
    fn should_hide_summary_when_confirmation_request_debug_printed() {
        // Arrange
        let request = ConfirmationRequest {
            tool: "forget_memory",
            capability: Capability::Memory,
            risk: RiskLevel::Sensitive,
            summary: "Oublier « code du portail : 1234 »".to_owned(),
        };

        // Act
        let printed = format!("{request:?}");

        // Assert
        assert!(!printed.contains("1234"));
    }
}
