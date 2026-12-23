//! Voix d'un profil (ADR-0020) : fermée par défaut, réglée par le profil déverrouillé seulement.

use nexus_core::ProfileId;
use rusqlite::{OptionalExtension as _, params};

use super::ProfileRegistry;
use super::pin::UnlockedProfile;
use crate::error::StorageError;

impl ProfileRegistry {
    /// Indique si le profil `id` a activé la voix.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileNotFound`] si le profil n'existe pas.
    pub fn voice_enabled(&self, id: &ProfileId) -> Result<bool, StorageError> {
        self.connection
            .query_row(
                "SELECT voice_enabled FROM profiles WHERE id = ?1",
                [id.as_str()],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(StorageError::ProfileNotFound)
    }

    /// Active ou coupe la voix du profil déverrouillé.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileNotFound`] si le profil n'existe plus.
    pub fn set_voice_enabled(
        &mut self,
        unlocked: &UnlockedProfile,
        enabled: bool,
    ) -> Result<(), StorageError> {
        let changed = self.connection.execute(
            "UPDATE profiles SET voice_enabled = ?2 WHERE id = ?1",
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
    fn should_keep_voice_off_when_profile_is_new() {
        // Arrange
        let registry = registry_with("melvyn");

        // Act
        let enabled = registry.voice_enabled(&melvyn()).expect("réglage lu");

        // Assert
        assert!(!enabled);
    }

    #[test]
    fn should_change_only_own_voice_when_enabled() {
        // Arrange
        let mut registry = registry_with("melvyn");
        registry.create(&profile("maman"), now()).expect("profil");

        // Act
        registry
            .set_voice_enabled(&unlocked(), true)
            .expect("voix activée");

        // Assert
        let maman = "maman".parse().expect("identifiant valide");
        let states = [&melvyn(), &maman].map(|id| registry.voice_enabled(id).expect("réglage lu"));
        assert_eq!(states, [true, false]);
    }

    #[test]
    fn should_return_not_found_when_profile_missing() {
        // Arrange
        let mut registry = ProfileRegistry::open_in_memory().expect("registre ouvert");

        // Act
        let result = registry.set_voice_enabled(&unlocked(), true);

        // Assert
        assert!(matches!(result, Err(StorageError::ProfileNotFound)));
    }
}
