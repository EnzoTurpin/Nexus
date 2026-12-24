//! Exécution d'une action et de son entrée d'audit dans une même transaction (ADR-0009).
//!
//! Une action sur la base ne peut pas réussir sans laisser de trace : si l'entrée d'audit ne
//! s'écrit pas, l'effet est annulé.

use std::ops::{Deref, DerefMut};

use jiff::Timestamp;

use super::ProfileStore;
use super::audit::{ActionOutcome, AuditEntry};
use crate::error::StorageError;

impl ProfileStore {
    /// Exécute `action`, puis consigne `entry_for(issue)`, dans une seule transaction. Si
    /// `action` échoue, son effet est annulé et l'échec est consigné.
    ///
    /// `action` ne doit pas ouvrir de transaction : elle tourne déjà dans celle-ci.
    ///
    /// # Errors
    ///
    /// Une [`StorageError`] si la transaction ou l'entrée d'audit échoue ; l'effet de l'action
    /// est alors annulé. Le résultat intérieur est celui de l'action.
    pub fn run_audited<T, E>(
        &mut self,
        now: Timestamp,
        entry_for: impl FnOnce(ActionOutcome) -> AuditEntry,
        action: impl FnOnce(&mut Self) -> Result<T, E>,
    ) -> Result<Result<T, E>, StorageError> {
        self.connection.execute_batch("BEGIN IMMEDIATE")?;
        let mut scope = OpenTransaction {
            store: self,
            committed: false,
        };
        scope.connection.execute_batch("SAVEPOINT action")?;
        let result = action(&mut scope);
        let outcome = if result.is_ok() {
            scope.connection.execute_batch("RELEASE action")?;
            ActionOutcome::Succeeded
        } else {
            scope
                .connection
                .execute_batch("ROLLBACK TO action; RELEASE action")?;
            ActionOutcome::Failed
        };
        scope.record_action(&entry_for(outcome), now)?;
        scope.connection.execute_batch("COMMIT")?;
        scope.committed = true;
        Ok(result)
    }
}

/// Transaction ouverte, annulée si elle n'est pas validée : une sortie anticipée ne laisse pas
/// la connexion au milieu d'une transaction.
struct OpenTransaction<'a> {
    store: &'a mut ProfileStore,
    committed: bool,
}

impl Deref for OpenTransaction<'_> {
    type Target = ProfileStore;

    fn deref(&self) -> &ProfileStore {
        self.store
    }
}

impl DerefMut for OpenTransaction<'_> {
    fn deref_mut(&mut self) -> &mut ProfileStore {
        self.store
    }
}

impl Drop for OpenTransaction<'_> {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        if let Err(error) = self.store.connection.execute_batch("ROLLBACK") {
            tracing::error!(%error, "annulation de la transaction d'audit impossible");
        }
    }
}

#[cfg(test)]
mod tests {
    use nexus_core::{Capability, Decision, RiskLevel};

    use super::*;
    use crate::profile_store::UserResponse;
    use crate::profile_store::tests::now;

    fn entry(outcome: ActionOutcome) -> AuditEntry {
        AuditEntry {
            tool: "remember",
            capability: Capability::Memory,
            risk: RiskLevel::Reversible,
            decision: Decision::Allow,
            user_response: None,
            outcome,
            call_id: None,
        }
    }

    fn memory_count(store: &ProfileStore) -> i64 {
        store
            .connection
            .query_row("SELECT count(*) FROM memories", [], |row| row.get(0))
            .expect("compte lu")
    }

    fn remember_then(store: &mut ProfileStore, fail: bool) -> Result<(), &'static str> {
        store
            .remember("Maman aime le thé", crate::MemorySource::default(), now())
            .expect("souvenir retenu");
        if fail { Err("échec") } else { Ok(()) }
    }

    #[test]
    fn should_keep_effect_and_record_success_when_action_succeeds() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        let result = store.run_audited(now(), entry, |store| remember_then(store, false));

        // Assert
        assert_eq!(result.expect("transaction validée"), Ok(()));
        assert_eq!(memory_count(&store), 1);
        let outcome = store.audit_log(1).expect("journal relu")[0].outcome;
        assert_eq!(outcome, ActionOutcome::Succeeded);
    }

    #[test]
    fn should_undo_effect_and_record_failure_when_action_fails() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        let result = store.run_audited(now(), entry, |store| remember_then(store, true));

        // Assert
        assert_eq!(result.expect("transaction validée"), Err("échec"));
        assert_eq!(memory_count(&store), 0);
        let outcome = store.audit_log(1).expect("journal relu")[0].outcome;
        assert_eq!(outcome, ActionOutcome::Failed);
    }

    #[test]
    fn should_undo_effect_when_audit_entry_violates_schema() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        let invalid = |outcome| AuditEntry {
            user_response: Some(UserResponse::Approved),
            ..entry(outcome)
        };

        // Act
        let result = store.run_audited(now(), invalid, |store| remember_then(store, false));

        // Assert
        assert!(matches!(result, Err(StorageError::Sqlite(_))));
        assert_eq!(memory_count(&store), 0);
    }

    #[test]
    fn should_accept_next_write_when_audited_action_was_undone() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        let invalid = |outcome| AuditEntry {
            user_response: Some(UserResponse::Approved),
            ..entry(outcome)
        };
        let undone = store.run_audited(now(), invalid, |store| remember_then(store, false));

        // Act
        let next = store.remember("Melvyn joue au foot", crate::MemorySource::default(), now());

        // Assert
        assert!(undone.is_err());
        assert!(next.is_ok());
    }
}
