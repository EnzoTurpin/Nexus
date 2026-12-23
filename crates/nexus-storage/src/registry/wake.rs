//! Appel « Nexus » à la voix (ADR-0020, D13) : coupé par défaut, réglé par le profil déverrouillé
//! seulement, puisqu'il laisse le micro ouvert.

use nexus_core::ProfileId;
use rusqlite::{OptionalExtension as _, params};

use super::ProfileRegistry;
use super::pin::UnlockedProfile;
use crate::error::StorageError;

impl ProfileRegistry {
    /// Indique si le profil `id` peut appeler NEXUS par son nom.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileNotFound`] si le profil n'existe pas.
    pub fn wake_enabled(&self, id: &ProfileId) -> Result<bool, StorageError> {
        self.connection
            .query_row(
                "SELECT wake_enabled FROM profiles WHERE id = ?1",
                [id.as_str()],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(StorageError::ProfileNotFound)
    }

    /// Active ou coupe l'appel par le nom pour le profil déverrouillé.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileNotFound`] si le profil n'existe plus.
    pub fn set_wake_enabled(
        &mut self,
        unlocked: &UnlockedProfile,
        enabled: bool,
    ) -> Result<(), StorageError> {
        let changed = self.connection.execute(
            "UPDATE profiles SET wake_enabled = ?2 WHERE id = ?1",
            params![unlocked.id().as_str(), enabled],
        )?;
        if changed == 0 {
            return Err(StorageError::ProfileNotFound);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::tests::{melvyn, now, profile, registry_with};

    fn unlocked() -> UnlockedProfile {
        UnlockedProfile::for_tests(melvyn())
    }

    #[test]
    fn should_keep_call_off_when_profile_is_new() {
        // Arrange
        let registry = registry_with("melvyn");

        // Act
        let enabled = registry.wake_enabled(&melvyn()).expect("réglage lu");

        // Assert
        assert!(!enabled);
    }

    #[test]
    fn should_change_only_own_call_when_enabled() {
        // Arrange
        let mut registry = registry_with("melvyn");
        registry.create(&profile("maman"), now()).expect("profil");

        // Act
        registry
            .set_wake_enabled(&unlocked(), true)
            .expect("appel activé");

        // Assert
        let maman = "maman".parse().expect("identifiant valide");
        let states = [&melvyn(), &maman].map(|id| registry.wake_enabled(id).expect("réglage lu"));
        assert_eq!(states, [true, false]);
    }

    #[test]
    fn should_return_not_found_when_profile_missing() {
        // Arrange
        let mut registry = ProfileRegistry::open_in_memory().expect("registre ouvert");

        // Act
        let result = registry.set_wake_enabled(&unlocked(), true);

        // Assert
        assert!(matches!(result, Err(StorageError::ProfileNotFound)));
    }
}
