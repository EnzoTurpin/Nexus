//! Journal d'audit des actions (ADR-0009), en ajout seul.
//!
//! Seuls le nom de l'outil et la décision sont gardés, jamais les arguments ni le résultat.

use jiff::Timestamp;
use nexus_core::{Capability, Decision, RiskLevel};
use rusqlite::params;

use super::ProfileStore;
use crate::convert::to_millis;
use crate::error::StorageError;

/// Réponse de l'utilisateur à une demande de confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserResponse {
    Approved,
    Rejected,
}

impl UserResponse {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Approved => "approved",
            Self::Rejected => "rejected",
        }
    }
}

/// Issue d'une action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionOutcome {
    Succeeded,
    Failed,
    /// Interrompue, par exemple par l'arrêt d'urgence.
    Cancelled,
    /// Jamais lancée : refusée par la politique ou par l'utilisateur.
    NotRun,
}

impl ActionOutcome {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::NotRun => "not_run",
        }
    }
}

/// Action à consigner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    /// Nom de l'outil, tiré du registre des outils : jamais un texte fourni par le modèle.
    pub tool: &'static str,
    pub capability: Capability,
    pub risk: RiskLevel,
    pub decision: Decision,
    /// Présente seulement si la décision demandait une confirmation.
    pub user_response: Option<UserResponse>,
    pub outcome: ActionOutcome,
}

impl ProfileStore {
    /// Consigne une action dans le journal d'audit.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si l'entrée viole le schéma, par exemple une réponse de
    /// l'utilisateur sans demande de confirmation.
    pub fn record_action(
        &mut self,
        entry: &AuditEntry,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        self.connection.execute(
            "INSERT INTO audit_log (at_ms, tool, capability, risk, decision, user_response, \
             outcome) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                to_millis(now),
                entry.tool,
                entry.capability.code(),
                entry.risk.as_str(),
                entry.decision.as_str(),
                entry.user_response.map(UserResponse::as_str),
                entry.outcome.as_str(),
            ],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_store::tests::now;

    fn entry() -> AuditEntry {
        AuditEntry {
            tool: "open_application",
            capability: Capability::Applications,
            risk: RiskLevel::Reversible,
            decision: Decision::Confirm,
            user_response: Some(UserResponse::Approved),
            outcome: ActionOutcome::Succeeded,
        }
    }

    fn store_with_action() -> ProfileStore {
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        store
            .record_action(&entry(), now())
            .expect("action consignée");
        store
    }

    #[test]
    fn should_store_action_when_recorded() {
        // Arrange
        let store = store_with_action();

        // Act
        let row: (String, String, String, String) = store
            .connection
            .query_row(
                "SELECT tool, decision, user_response, outcome FROM audit_log",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .expect("action relue");

        // Assert
        assert_eq!(
            row,
            (
                "open_application".to_owned(),
                "confirm".to_owned(),
                "approved".to_owned(),
                "succeeded".to_owned()
            )
        );
    }

    #[test]
    fn should_store_capability_code_when_recorded() {
        // Arrange
        let store = store_with_action();

        // Act
        let capability: i64 = store
            .connection
            .query_row("SELECT capability FROM audit_log", [], |row| row.get(0))
            .expect("capacité relue");

        // Assert
        assert_eq!(capability, i64::from(Capability::Applications.code()));
    }

    #[test]
    fn should_reject_user_response_when_decision_is_not_confirm() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        let mut allowed = entry();
        allowed.decision = Decision::Allow;

        // Act
        let result = store.record_action(&allowed, now());

        // Assert
        assert!(matches!(result, Err(StorageError::Sqlite(_))));
    }

    #[test]
    fn should_refuse_update_when_audit_updated_directly() {
        // Arrange
        let store = store_with_action();

        // Act
        let result = store
            .connection
            .execute("UPDATE audit_log SET outcome = 'failed'", []);

        // Assert
        assert!(result.is_err());
    }

    #[test]
    fn should_refuse_delete_when_audit_deleted_directly() {
        // Arrange
        let store = store_with_action();

        // Act
        let result = store.connection.execute("DELETE FROM audit_log", []);

        // Assert
        assert!(result.is_err());
    }

    #[test]
    fn should_reject_success_when_decision_is_deny() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        let mut denied = entry();
        denied.decision = Decision::Deny;
        denied.user_response = None;

        // Act
        let result = store.record_action(&denied, now());

        // Assert
        assert!(matches!(result, Err(StorageError::Sqlite(_))));
    }

    #[test]
    fn should_reject_success_when_confirmation_was_rejected() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        let mut rejected = entry();
        rejected.user_response = Some(UserResponse::Rejected);

        // Act
        let result = store.record_action(&rejected, now());

        // Assert
        assert!(matches!(result, Err(StorageError::Sqlite(_))));
    }
}
