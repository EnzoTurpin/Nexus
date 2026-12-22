//! Lecture du journal d'audit, pour l'écran d'audit et les tests.

use jiff::Timestamp;
use nexus_core::{Capability, Decision, RiskLevel};

use super::ProfileStore;
use super::audit::{ActionOutcome, UserResponse};
use crate::convert::from_millis;
use crate::error::StorageError;

/// Action relue dans le journal d'audit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    pub at: Timestamp,
    pub tool: String,
    pub capability: Capability,
    pub risk: RiskLevel,
    pub decision: Decision,
    pub user_response: Option<UserResponse>,
    pub outcome: ActionOutcome,
    pub call_id: Option<String>,
}

type Row = (
    i64,
    String,
    u8,
    String,
    String,
    Option<String>,
    String,
    Option<String>,
);

impl ProfileStore {
    /// Les `limit` dernières actions consignées, de la plus récente à la plus ancienne.
    ///
    /// # Errors
    ///
    /// [`StorageError::CorruptValue`] si une valeur relue est hors de son domaine ;
    /// [`StorageError::Sqlite`] si la lecture échoue.
    pub fn audit_log(&self, limit: u32) -> Result<Vec<AuditRecord>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT at_ms, tool, capability, risk, decision, user_response, outcome, call_id \
             FROM audit_log ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([i64::from(limit)], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
                row.get(7)?,
            ))
        })?;
        rows.map(|row| record(row?)).collect()
    }
}

fn record(row: Row) -> Result<AuditRecord, StorageError> {
    let (at_ms, tool, capability, risk, decision, user_response, outcome, call_id) = row;
    let corrupt = |_| StorageError::CorruptValue;
    Ok(AuditRecord {
        at: from_millis(at_ms)?,
        tool,
        capability: Capability::from_code(capability).map_err(corrupt)?,
        risk: risk.parse().map_err(corrupt)?,
        decision: decision.parse().map_err(corrupt)?,
        user_response: user_response
            .as_deref()
            .map(UserResponse::from_code)
            .transpose()?,
        outcome: ActionOutcome::from_code(&outcome)?,
        call_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection;
    use crate::profile_store::AuditEntry;
    use crate::profile_store::MIGRATIONS;
    use crate::profile_store::tests::now;

    fn entry(tool: &'static str) -> AuditEntry {
        AuditEntry {
            tool,
            capability: Capability::Memory,
            risk: RiskLevel::Sensitive,
            decision: Decision::Confirm,
            user_response: Some(UserResponse::Rejected),
            outcome: ActionOutcome::NotRun,
            call_id: Some("toolu_9".to_owned()),
        }
    }

    fn store_with(tools: &[&'static str]) -> ProfileStore {
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        for tool in tools {
            store
                .record_action(&entry(tool), now())
                .expect("action consignée");
        }
        store
    }

    #[test]
    fn should_return_newest_first_when_audit_log_read() {
        // Arrange
        let store = store_with(&["remember", "forget_memory"]);

        // Act
        let records = store.audit_log(10).expect("journal relu");

        // Assert
        let tools: Vec<&str> = records.iter().map(|record| record.tool.as_str()).collect();
        assert_eq!(tools, ["forget_memory", "remember"]);
    }

    #[test]
    fn should_limit_records_when_audit_log_read() {
        // Arrange
        let store = store_with(&["a", "b", "c"]);

        // Act
        let records = store.audit_log(2).expect("journal relu");

        // Assert
        assert_eq!(records.len(), 2);
    }

    #[test]
    fn should_read_every_field_when_action_recorded() {
        // Arrange
        let store = store_with(&["update_memory"]);

        // Act
        let records = store.audit_log(1).expect("journal relu");

        // Assert
        assert_eq!(
            records,
            [AuditRecord {
                at: now(),
                tool: "update_memory".to_owned(),
                capability: Capability::Memory,
                risk: RiskLevel::Sensitive,
                decision: Decision::Confirm,
                user_response: Some(UserResponse::Rejected),
                outcome: ActionOutcome::NotRun,
                call_id: Some("toolu_9".to_owned()),
            }]
        );
    }

    #[test]
    fn should_keep_actions_when_profile_migrated_from_v6() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        let path = dir.path().join("melvyn.sqlite");
        let mut old = ProfileStore {
            connection: connection::open_file(&path, &MIGRATIONS[..6]).expect("base v6"),
            owner: None,
        };
        old.record_action(&entry("remember"), now())
            .expect("action v6");
        let before = old.audit_log(10).expect("journal v6");
        drop(old);

        // Act
        let connection = connection::open_file(&path, MIGRATIONS).expect("base migrée");

        // Assert
        let migrated = ProfileStore {
            connection,
            owner: None,
        };
        assert_eq!(migrated.audit_log(10).expect("journal relu"), before);
    }
}
