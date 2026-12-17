//! Pose et retrait du PIN par le profil déverrouillé lui-même.

use nexus_core::{ProfileId, check_pin_format};
use rusqlite::{Connection, params};

use super::ProfileRegistry;
use super::pin::UnlockedProfile;
use super::pin_failures::read_pin_state;
use crate::error::StorageError;
use crate::pin_hash::hash_pin;

impl ProfileRegistry {
    /// Indique si le profil est protégé par un PIN.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileNotFound`] si le profil n'existe pas.
    pub fn has_pin(&self, id: &ProfileId) -> Result<bool, StorageError> {
        Ok(read_pin_state(&self.connection, id)?.hash.is_some())
    }

    /// Pose ou remplace le PIN du profil déverrouillé, et remet ses échecs à zéro.
    ///
    /// # Errors
    ///
    /// [`StorageError::InvalidPin`] si le PIN ne compte pas 4 à 8 chiffres,
    /// [`StorageError::ProfileNotFound`] si le profil a disparu.
    pub fn set_pin(&mut self, unlocked: &UnlockedProfile, pin: &str) -> Result<(), StorageError> {
        check_pin_format(pin)?;
        let hash = hash_pin(pin)?;
        write_pin(&self.connection, unlocked.id(), Some(&hash))
    }

    /// Retire le PIN du profil déverrouillé : il s'ouvrira sans code.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileNotFound`] si le profil a disparu.
    pub fn clear_pin(&mut self, unlocked: &UnlockedProfile) -> Result<(), StorageError> {
        write_pin(&self.connection, unlocked.id(), None)
    }
}

/// Remplace le hash du PIN et remet les échecs à zéro.
pub(super) fn write_pin(
    connection: &Connection,
    id: &ProfileId,
    hash: Option<&str>,
) -> Result<(), StorageError> {
    let changed = connection.execute(
        "UPDATE profiles SET pin_hash = ?2, pin_failures = 0, pin_last_failure_ms = NULL \
         WHERE id = ?1",
        params![id.as_str(), hash],
    )?;
    if changed == 0 {
        return Err(StorageError::ProfileNotFound);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::tests::{
        PIN, melvyn, now, registry_with, registry_with_pin, seed_failures, stored_failures,
    };

    fn stored_hash(registry: &ProfileRegistry) -> String {
        registry
            .connection
            .query_row("SELECT pin_hash FROM profiles", [], |row| row.get(0))
            .expect("hash lu")
    }

    fn melvyn_unlocked() -> UnlockedProfile {
        UnlockedProfile::for_tests(melvyn())
    }

    #[test]
    fn should_have_no_pin_when_profile_is_new() {
        // Arrange
        let registry = registry_with("melvyn");

        // Act
        let has_pin = registry.has_pin(&melvyn()).expect("état lu");

        // Assert
        assert!(!has_pin);
    }

    #[test]
    fn should_report_pin_when_set() {
        // Arrange
        let registry = registry_with_pin();

        // Act
        let has_pin = registry.has_pin(&melvyn()).expect("état lu");

        // Assert
        assert!(has_pin);
    }

    #[test]
    fn should_store_argon2id_hash_when_pin_set() {
        // Arrange
        let registry = registry_with_pin();

        // Act
        let stored = stored_hash(&registry);

        // Assert
        assert!(stored.starts_with("$argon2id$"));
    }

    #[test]
    fn should_not_store_plain_pin_when_set() {
        // Arrange
        let registry = registry_with_pin();

        // Act
        let stored = stored_hash(&registry);

        // Assert
        assert!(!stored.contains(PIN));
    }

    #[test]
    fn should_reject_pin_when_format_invalid() {
        // Arrange
        let mut registry = registry_with("melvyn");

        // Act
        let result = registry.set_pin(&melvyn_unlocked(), "12a4");

        // Assert
        assert!(matches!(result, Err(StorageError::InvalidPin(_))));
    }

    #[test]
    fn should_reset_failures_when_pin_set() {
        // Arrange
        let mut registry = registry_with_pin();
        seed_failures(&registry, 3, now());

        // Act
        registry
            .set_pin(&melvyn_unlocked(), "9999")
            .expect("PIN changé");

        // Assert
        assert_eq!(stored_failures(&registry), 0);
    }

    #[test]
    fn should_reset_failures_when_pin_cleared() {
        // Arrange
        let mut registry = registry_with_pin();
        seed_failures(&registry, 5, now());

        // Act
        registry.clear_pin(&melvyn_unlocked()).expect("PIN retiré");

        // Assert
        assert_eq!(stored_failures(&registry), 0);
    }

    #[test]
    fn should_return_not_found_when_reading_pin_of_missing_profile() {
        // Arrange
        let registry = registry_with("melvyn");
        let maman: ProfileId = "maman".parse().expect("identifiant valide");

        // Act
        let result = registry.has_pin(&maman);

        // Assert
        assert!(matches!(result, Err(StorageError::ProfileNotFound)));
    }

    #[test]
    fn should_return_not_found_when_clearing_pin_of_missing_profile() {
        // Arrange
        let mut registry = ProfileRegistry::open_in_memory().expect("registre ouvert");

        // Act
        let result = registry.clear_pin(&melvyn_unlocked());

        // Assert
        assert!(matches!(result, Err(StorageError::ProfileNotFound)));
    }
}
