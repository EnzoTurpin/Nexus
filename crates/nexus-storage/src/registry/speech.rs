//! Lecture des réponses à voix haute (ADR-0020). Ces réglages ne donnent aucun droit et n'ouvrent
//! pas le micro : le PIN n'est pas redemandé pour les changer.

use nexus_core::ProfileId;
use rusqlite::{OptionalExtension as _, params};

use super::ProfileRegistry;
use crate::error::StorageError;

/// Nombre de voix, numérotées à partir de zéro.
pub const SPEECH_VOICES: u8 = 10;

/// Lecture des réponses pour un profil.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeechSettings {
    /// NEXUS lit ses réponses aux messages dictés.
    pub enabled: bool,
    /// Voix choisie, inférieure à [`SPEECH_VOICES`].
    pub voice: u8,
}

impl ProfileRegistry {
    /// Réglages de lecture du profil `id`.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileNotFound`] si le profil n'existe pas.
    pub fn speech_settings(&self, id: &ProfileId) -> Result<SpeechSettings, StorageError> {
        self.connection
            .query_row(
                "SELECT speech_enabled, speech_voice FROM profiles WHERE id = ?1",
                [id.as_str()],
                |row| {
                    Ok(SpeechSettings {
                        enabled: row.get(0)?,
                        voice: row.get(1)?,
                    })
                },
            )
            .optional()?
            .ok_or(StorageError::ProfileNotFound)
    }

    /// Remplace les réglages de lecture du profil `id`.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileNotFound`] si le profil n'existe plus, [`StorageError::Sqlite`] si la
    /// voix n'existe pas.
    pub fn set_speech_settings(
        &mut self,
        id: &ProfileId,
        settings: SpeechSettings,
    ) -> Result<(), StorageError> {
        let changed = self.connection.execute(
            "UPDATE profiles SET speech_enabled = ?2, speech_voice = ?3 WHERE id = ?1",
            params![id.as_str(), settings.enabled, settings.voice],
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

    const DEFAULT: SpeechSettings = SpeechSettings {
        enabled: true,
        voice: 9,
    };
    const CHOSEN: SpeechSettings = SpeechSettings {
        enabled: false,
        voice: 2,
    };

    #[test]
    fn should_read_answers_with_tenth_voice_when_profile_is_new() {
        // Arrange
        let registry = registry_with("melvyn");

        // Act
        let settings = registry.speech_settings(&melvyn()).expect("réglages lus");

        // Assert
        assert_eq!(settings, DEFAULT);
    }

    #[test]
    fn should_change_only_own_settings_when_saved() {
        // Arrange
        let mut registry = registry_with("melvyn");
        registry.create(&profile("maman"), now()).expect("profil");

        // Act
        registry
            .set_speech_settings(&melvyn(), CHOSEN)
            .expect("réglages enregistrés");

        // Assert
        let maman = "maman".parse().expect("identifiant valide");
        let read = [&melvyn(), &maman].map(|id| registry.speech_settings(id).expect("lus"));
        assert_eq!(read, [CHOSEN, DEFAULT]);
    }

    #[test]
    fn should_refuse_voice_when_it_does_not_exist() {
        // Arrange
        let mut registry = registry_with("melvyn");
        let unknown = SpeechSettings {
            enabled: true,
            voice: SPEECH_VOICES,
        };

        // Act
        let result = registry.set_speech_settings(&melvyn(), unknown);

        // Assert
        assert!(matches!(result, Err(StorageError::Sqlite(_))));
    }

    #[test]
    fn should_return_not_found_when_profile_missing() {
        // Arrange
        let mut registry = ProfileRegistry::open_in_memory().expect("registre ouvert");

        // Act
        let result = registry.set_speech_settings(&melvyn(), CHOSEN);

        // Assert
        assert!(matches!(result, Err(StorageError::ProfileNotFound)));
    }
}
