//! Réinitialisation du PIN d'un profil depuis un autre (ADR-0007, ADR-0013).
//!
//! Elle exige le profil qui réinitialise déverrouillé, donc son propre PIN s'il en a un, et
//! laisse une trace en ajout seul que le propriétaire retrouve dans ses réglages.

use jiff::Timestamp;
use nexus_core::ProfileId;
use rusqlite::{TransactionBehavior, params};

use super::ProfileRegistry;
use super::pin::UnlockedProfile;
use super::pin_failures::read_pin_state;
use super::pin_update::write_pin;
use crate::convert::{from_millis, to_millis};
use crate::error::StorageError;

/// Trace d'une réinitialisation de PIN.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinReset {
    /// Profil qui a réinitialisé le PIN.
    pub reset_by: ProfileId,
    pub at: Timestamp,
}

impl ProfileRegistry {
    /// Retire le PIN de `target` à la demande du profil déverrouillé `by`, et le consigne.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileNotFound`] si `target` n'existe pas, [`StorageError::OwnPinReset`]
    /// si `target` est `by` : son propre PIN se change avec l'ancien (ADR-0013),
    /// [`StorageError::NoPinToReset`] si `target` n'a pas de PIN : la trace ne doit noter que de
    /// vraies réinitialisations, pour que la plus récente reste la bonne.
    pub fn reset_pin(
        &mut self,
        by: &UnlockedProfile,
        target: &ProfileId,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        if by.id() == target {
            return Err(StorageError::OwnPinReset);
        }
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if read_pin_state(&transaction, target)?.hash.is_none() {
            return Err(StorageError::NoPinToReset);
        }
        write_pin(&transaction, target, None)?;
        transaction.execute(
            "INSERT INTO pin_resets (profile_id, reset_by, at_ms) VALUES (?1, ?2, ?3)",
            params![target.as_str(), by.id().as_str(), to_millis(now)],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Réinitialisations du PIN d'un profil, de la plus récente à la plus ancienne.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue ou contient une valeur invalide.
    pub fn pin_resets(&self, id: &ProfileId) -> Result<Vec<PinReset>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT reset_by, at_ms FROM pin_resets WHERE profile_id = ?1 ORDER BY id DESC",
        )?;
        let rows = statement.query_map([id.as_str()], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?;
        rows.map(|row| {
            let (reset_by, at_ms) = row?;
            Ok(PinReset {
                reset_by: reset_by.parse().map_err(|_| StorageError::CorruptValue)?,
                at: from_millis(at_ms)?,
            })
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::tests::{melvyn, now, profile, registry_with_pin};

    fn maman() -> ProfileId {
        "maman".parse().expect("identifiant valide")
    }

    fn registry_reset_by_maman() -> ProfileRegistry {
        let mut registry = registry_with_pin();
        registry
            .create(&profile("maman"), now())
            .expect("profil créé");
        let by = UnlockedProfile::for_tests(maman());
        registry
            .reset_pin(&by, &melvyn(), now())
            .expect("PIN réinitialisé");
        registry
    }

    #[test]
    fn should_remove_pin_when_reset() {
        // Arrange
        let registry = registry_reset_by_maman();

        // Act
        let has_pin = registry.has_pin(&melvyn()).expect("état lu");

        // Assert
        assert!(!has_pin);
    }

    #[test]
    fn should_record_who_reset_pin_and_when() {
        // Arrange
        let registry = registry_reset_by_maman();

        // Act
        let resets = registry.pin_resets(&melvyn()).expect("traces lues");

        // Assert
        assert_eq!(
            resets,
            [PinReset {
                reset_by: maman(),
                at: now()
            }]
        );
    }

    #[test]
    fn should_return_not_found_when_resetting_missing_profile() {
        // Arrange
        let mut registry = registry_with_pin();
        let by = UnlockedProfile::for_tests(melvyn());

        // Act
        let result = registry.reset_pin(&by, &maman(), now());

        // Assert
        assert!(matches!(result, Err(StorageError::ProfileNotFound)));
    }

    #[test]
    fn should_refuse_reset_when_target_is_resetting_profile() {
        // Arrange
        let mut registry = registry_with_pin();
        let by = UnlockedProfile::for_tests(melvyn());

        // Act
        let result = registry.reset_pin(&by, &melvyn(), now());

        // Assert
        assert!(matches!(result, Err(StorageError::OwnPinReset)));
        assert!(registry.has_pin(&melvyn()).expect("état lu"));
    }

    #[test]
    fn should_refuse_reset_when_target_has_no_pin() {
        // Arrange
        let mut registry = registry_reset_by_maman();
        let by = UnlockedProfile::for_tests(maman());

        // Act
        let result = registry.reset_pin(&by, &melvyn(), now());

        // Assert
        assert!(matches!(result, Err(StorageError::NoPinToReset)));
        assert_eq!(
            registry.pin_resets(&melvyn()).expect("traces lues").len(),
            1
        );
    }

    #[test]
    fn should_refuse_delete_when_reset_trace_deleted_directly() {
        // Arrange
        let registry = registry_reset_by_maman();

        // Act
        let result = registry.connection.execute("DELETE FROM pin_resets", []);

        // Assert
        assert!(result.is_err());
    }

    #[test]
    fn should_refuse_update_when_reset_trace_updated_directly() {
        // Arrange
        let registry = registry_reset_by_maman();

        // Act
        let result = registry
            .connection
            .execute("UPDATE pin_resets SET reset_by = 'melvyn'", []);

        // Assert
        assert!(result.is_err());
    }
}
