//! Index des rappels en attente (ADR-0016, D4) : profil, identifiant du rappel et instant,
//! jamais le texte. La base du profil fait foi ; la session recopie ici ses rappels en attente
//! chaque fois qu'elle les a peut-être changés.

use jiff::Timestamp;
use nexus_core::ProfileId;
use rusqlite::{TransactionBehavior, params};

use super::ProfileRegistry;
use crate::convert::{from_millis, to_millis};
use crate::error::StorageError;
use crate::profile_store::ReminderId;

impl ProfileRegistry {
    /// Remplace l'index des rappels du profil par `alarms`.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileNotFound`] si le profil n'existe pas, [`StorageError::Sqlite`] si
    /// la base échoue.
    pub fn replace_alarms(
        &mut self,
        profile: &ProfileId,
        alarms: &[(ReminderId, Timestamp)],
    ) -> Result<(), StorageError> {
        self.get(profile)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute(
            "DELETE FROM reminder_alarms WHERE profile_id = ?1",
            [profile.as_str()],
        )?;
        {
            let mut insert = transaction.prepare(
                "INSERT INTO reminder_alarms (profile_id, reminder_id, due_at_ms) \
                 VALUES (?1, ?2, ?3)",
            )?;
            for (reminder, due_at) in alarms {
                insert.execute(params![
                    profile.as_str(),
                    reminder.as_i64(),
                    to_millis(*due_at)
                ])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// Rappels en attente du profil, le plus proche d'abord.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue ou contient une valeur invalide.
    pub fn alarms_of(
        &self,
        profile: &ProfileId,
    ) -> Result<Vec<(ReminderId, Timestamp)>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT reminder_id, due_at_ms FROM reminder_alarms WHERE profile_id = ?1 \
             ORDER BY due_at_ms, reminder_id",
        )?;
        let rows = statement.query_map([profile.as_str()], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
        })?;
        rows.map(|row| {
            let (id, due_ms) = row?;
            Ok((ReminderId::from_raw(id), from_millis(due_ms)?))
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use jiff::SignedDuration;

    use super::*;
    use crate::registry::tests::{melvyn as sample_id, registry_with};

    fn at(hours: i64) -> Timestamp {
        Timestamp::UNIX_EPOCH + SignedDuration::from_hours(hours)
    }

    #[test]
    fn should_replace_previous_alarms_when_profile_synced_again() {
        // Arrange
        let mut registry = registry_with("melvyn");
        let first = [
            (ReminderId::from_raw(1), at(1)),
            (ReminderId::from_raw(2), at(2)),
        ];
        registry
            .replace_alarms(&sample_id(), &first)
            .expect("index écrit");

        // Act
        registry
            .replace_alarms(&sample_id(), &[(ReminderId::from_raw(2), at(2))])
            .expect("index réécrit");

        // Assert
        let alarms = registry.alarms_of(&sample_id()).expect("index lu");
        assert_eq!(alarms, [(ReminderId::from_raw(2), at(2))]);
    }

    #[test]
    fn should_refuse_alarms_when_profile_unknown() {
        // Arrange
        let mut registry = ProfileRegistry::open_in_memory().expect("registre ouvert");

        // Act
        let result = registry.replace_alarms(&sample_id(), &[(ReminderId::from_raw(1), at(1))]);

        // Assert
        assert!(matches!(result, Err(StorageError::ProfileNotFound)));
    }
}
