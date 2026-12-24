//! État de l'application commun aux profils (ADR-0016) : ce qui a déjà été fait une fois.

use super::ProfileRegistry;
use crate::error::StorageError;
use crate::installation::Installation;

impl ProfileRegistry {
    /// Réserve l'activation d'office du démarrage avec Windows : vrai la première fois
    /// seulement, faux ensuite, pour ne jamais revenir sur le choix de l'utilisateur.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si la base échoue.
    pub fn claim_autostart_default(&mut self) -> Result<bool, StorageError> {
        let changed = self.connection.execute(
            "UPDATE app_state SET autostart_default_applied = 1 \
             WHERE id = 1 AND autostart_default_applied = 0",
            [],
        )?;
        Ok(changed > 0)
    }

    /// Dossier choisi pour la seconde copie des sauvegardes (ADR-0024).
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si la base échoue.
    pub fn backup_folder(&self) -> Result<Option<String>, StorageError> {
        Ok(self.connection.query_row(
            "SELECT backup_folder FROM app_state WHERE id = 1",
            [],
            |row| row.get(0),
        )?)
    }

    /// Nom de cette installation parmi les sauvegardes d'un même disque.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si la base échoue.
    pub fn installation(&self) -> Result<Installation, StorageError> {
        let name: String = self.connection.query_row(
            "SELECT installation FROM app_state WHERE id = 1",
            [],
            |row| row.get(0),
        )?;
        Installation::parse(&name).ok_or(StorageError::CorruptValue)
    }

    /// Change ce dossier ; `None` arrête la seconde copie.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si la base échoue.
    pub fn set_backup_folder(&mut self, folder: Option<&str>) -> Result<(), StorageError> {
        self.connection.execute(
            "UPDATE app_state SET backup_folder = ?1 WHERE id = 1",
            [folder],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::MIGRATIONS;
    use super::*;
    use crate::connection;

    #[test]
    fn should_claim_autostart_default_when_never_applied() {
        // Arrange
        let mut registry = ProfileRegistry::open_in_memory().expect("registre ouvert");

        // Act
        let claimed = registry.claim_autostart_default().expect("réservé");

        // Assert
        assert!(claimed);
    }

    #[test]
    fn should_refuse_autostart_default_when_already_applied() {
        // Arrange
        let mut registry = ProfileRegistry::open_in_memory().expect("registre ouvert");
        registry.claim_autostart_default().expect("réservé");

        // Act
        let claimed = registry.claim_autostart_default().expect("lu");

        // Assert
        assert!(!claimed);
    }

    #[test]
    fn should_name_each_installation_differently() {
        // Arrange
        let one = ProfileRegistry::open_in_memory().expect("registre ouvert");
        let other = ProfileRegistry::open_in_memory().expect("registre ouvert");

        // Act
        let names = (
            one.installation().expect("nom lu"),
            other.installation().expect("nom lu"),
        );

        // Assert
        assert_ne!(names.0, names.1);
    }

    #[test]
    fn should_forget_backup_folder_when_removed() {
        // Arrange
        let mut registry = ProfileRegistry::open_in_memory().expect("registre ouvert");
        registry.set_backup_folder(Some(r"E:\")).expect("choisi");
        let chosen = registry.backup_folder().expect("lu");

        // Act
        registry.set_backup_folder(None).expect("oublié");

        // Assert
        let forgotten = registry.backup_folder().expect("lu");
        assert_eq!((chosen.as_deref(), forgotten), (Some(r"E:\"), None));
    }

    #[test]
    fn should_keep_alarms_when_version_three_registry_migrated() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        let path = dir.path().join("registre.sqlite");
        let old = connection::open_file(&path, &MIGRATIONS[..3]).expect("registre v3");
        old.execute_batch(
            "INSERT INTO profiles (id, display_name, autonomy, capabilities, created_at_ms) \
             VALUES ('melvyn', 'Melvyn', 'cautious', 0, 0); \
             INSERT INTO reminder_alarms (profile_id, reminder_id, due_at_ms) \
             VALUES ('melvyn', 1, 0);",
        )
        .expect("échéance écrite");
        drop(old);

        // Act
        let migrated = connection::open_file(&path, MIGRATIONS).expect("registre migré");

        // Assert
        let kept: i64 = migrated
            .query_row("SELECT count(*) FROM reminder_alarms", [], |row| row.get(0))
            .expect("échéances comptées");
        assert_eq!(kept, 1);
    }
}
