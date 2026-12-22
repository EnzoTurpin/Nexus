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

    pub(super) fn from_code(code: &str) -> Result<Self, StorageError> {
        match code {
            "approved" => Ok(Self::Approved),
            "rejected" => Ok(Self::Rejected),
            _ => Err(StorageError::CorruptValue),
        }
    }
}

/// Issue d'une action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionOutcome {
    /// Intention d'une action hors de la base, consignée avant d'agir ; son issue suit.
    Started,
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
            Self::Started => "started",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::NotRun => "not_run",
        }
    }

    pub(super) fn from_code(code: &str) -> Result<Self, StorageError> {
        match code {
            "started" => Ok(Self::Started),
            "succeeded" => Ok(Self::Succeeded),
            "failed" => Ok(Self::Failed),
            "cancelled" => Ok(Self::Cancelled),
            "not_run" => Ok(Self::NotRun),
            _ => Err(StorageError::CorruptValue),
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
    /// Identifiant de l'appel d'outil donné par l'API, s'il y en a un.
    pub call_id: Option<String>,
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
             outcome, call_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                to_millis(now),
                entry.tool,
                entry.capability.code(),
                entry.risk.as_str(),
                entry.decision.as_str(),
                entry.user_response.map(UserResponse::as_str),
                entry.outcome.as_str(),
                entry.call_id,
            ],
        )?;
        Ok(())
    }

    /// Dit si l'appel d'outil `call_id` est déjà consigné.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si la lecture échoue.
    pub fn is_call_audited(&self, call_id: &str) -> Result<bool, StorageError> {
        let found = self.connection.query_row(
            "SELECT EXISTS (SELECT 1 FROM audit_log WHERE call_id = ?1)",
            [call_id],
            |row| row.get(0),
        )?;
        Ok(found)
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
            call_id: Some("toolu_1".to_owned()),
        }
    }

    fn accepts(
        decision: Decision,
        user_response: Option<UserResponse>,
        outcome: ActionOutcome,
    ) -> bool {
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        let candidate = AuditEntry {
            decision,
            user_response,
            outcome,
            ..entry()
        };
        store.record_action(&candidate, now()).is_ok()
    }

    #[test]
    fn should_accept_entry_when_denied_and_not_run() {
        // Arrange
        let (decision, outcome) = (Decision::Deny, ActionOutcome::NotRun);

        // Act
        let accepted = accepts(decision, None, outcome);

        // Assert
        assert!(accepted);
    }

    #[test]
    fn should_accept_entry_when_confirm_not_run_without_response() {
        // Arrange
        let (decision, outcome) = (Decision::Confirm, ActionOutcome::NotRun);

        // Act
        let accepted = accepts(decision, None, outcome);

        // Assert
        assert!(accepted);
    }

    #[test]
    fn should_accept_entry_when_confirm_rejected_and_not_run() {
        // Arrange
        let response = Some(UserResponse::Rejected);

        // Act
        let accepted = accepts(Decision::Confirm, response, ActionOutcome::NotRun);

        // Assert
        assert!(accepted);
    }

    #[test]
    fn should_accept_entry_when_confirm_cancelled_without_response() {
        // Arrange
        let (decision, outcome) = (Decision::Confirm, ActionOutcome::Cancelled);

        // Act
        let accepted = accepts(decision, None, outcome);

        // Assert
        assert!(accepted);
    }

    #[test]
    fn should_reject_entry_when_confirm_succeeded_without_response() {
        // Arrange
        let (decision, outcome) = (Decision::Confirm, ActionOutcome::Succeeded);

        // Act
        let accepted = accepts(decision, None, outcome);

        // Assert
        assert!(!accepted);
    }

    #[test]
    fn should_accept_intention_when_confirm_approved() {
        // Arrange
        let response = Some(UserResponse::Approved);

        // Act
        let accepted = accepts(Decision::Confirm, response, ActionOutcome::Started);

        // Assert
        assert!(accepted);
    }

    #[test]
    fn should_reject_intention_when_confirm_has_no_response() {
        // Act
        let accepted = accepts(Decision::Confirm, None, ActionOutcome::Started);

        // Assert
        assert!(!accepted);
    }

    #[test]
    fn should_reject_entry_when_denied_with_approval() {
        // Arrange
        let response = Some(UserResponse::Approved);

        // Act
        let accepted = accepts(Decision::Deny, response, ActionOutcome::NotRun);

        // Assert
        assert!(!accepted);
    }

    #[test]
    fn should_reject_entry_when_denied_and_cancelled() {
        // Arrange
        let (decision, outcome) = (Decision::Deny, ActionOutcome::Cancelled);

        // Act
        let accepted = accepts(decision, None, outcome);

        // Assert
        assert!(!accepted);
    }

    #[test]
    fn should_reject_entry_when_rejected_and_cancelled() {
        // Arrange
        let response = Some(UserResponse::Rejected);

        // Act
        let accepted = accepts(Decision::Confirm, response, ActionOutcome::Cancelled);

        // Assert
        assert!(!accepted);
    }

    #[test]
    fn should_report_call_audited_when_entry_has_its_id() {
        // Arrange
        let store = store_with_action();

        // Act
        let audited = (
            store.is_call_audited("toolu_1").expect("lecture"),
            store.is_call_audited("toolu_2").expect("lecture"),
        );

        // Assert
        assert_eq!(audited, (true, false));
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
