//! Dossiers que le profil ouvre à NEXUS (ADR-0018). Aucun au départ.

use std::fmt;

use jiff::Timestamp;
use rusqlite::params;

use super::ProfileStore;
use crate::convert::to_millis;
use crate::error::StorageError;
use crate::registry::UnlockedProfile;

/// Dossier autorisé. `Debug` ne donne pas son chemin : il est personnel.
#[derive(Clone, PartialEq, Eq)]
pub struct AllowedFolder {
    /// Jamais réutilisé après un retrait.
    pub id: i64,
    /// Chemin complet et résolu au moment du choix.
    pub path: String,
}

impl fmt::Debug for AllowedFolder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AllowedFolder")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl ProfileStore {
    /// Dossiers autorisés, par chemin.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue.
    pub fn allowed_folders(&self) -> Result<Vec<AllowedFolder>, StorageError> {
        let mut statement = self
            .connection
            .prepare("SELECT id, path FROM allowed_folders ORDER BY path")?;
        let rows = statement.query_map([], |row| {
            Ok(AllowedFolder {
                id: row.get(0)?,
                path: row.get(1)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Autorise le dossier `path` et retire d'un même bloc `absorbed`, ses sous-dossiers déjà
    /// enregistrés : retirer `path` plus tard fermera bien tout. `proof` atteste que le PIN de ce profil vient d'être redemandé.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileMismatch`] si `proof` est celle d'un autre profil, [`StorageError`]
    /// si le dossier est déjà enregistré ou si la base échoue.
    pub fn allow_folder(
        &mut self,
        proof: &UnlockedProfile,
        path: &str,
        absorbed: &[i64],
        now: Timestamp,
    ) -> Result<(), StorageError> {
        self.check_owner(proof)?;
        let transaction = self.connection.transaction()?;
        for id in absorbed {
            transaction.execute("DELETE FROM allowed_folders WHERE id = ?1", params![id])?;
        }
        transaction.execute(
            "INSERT INTO allowed_folders (path, added_at_ms) VALUES (?1, ?2)",
            params![path, to_millis(now)],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Retire le dossier `id` ; sans effet s'il l'est déjà.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileMismatch`] si `proof` est celle d'un autre profil, [`StorageError`]
    /// si la base échoue.
    pub fn forbid_folder(&mut self, proof: &UnlockedProfile, id: i64) -> Result<(), StorageError> {
        self.check_owner(proof)?;
        self.connection
            .execute("DELETE FROM allowed_folders WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Retire tous les dossiers sans preuve de PIN, pour les tests de l'agent.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue.
    #[cfg(any(test, feature = "test-util"))]
    pub fn forbid_folders_for_tests(&mut self) -> Result<(), StorageError> {
        self.connection.execute("DELETE FROM allowed_folders", [])?;
        Ok(())
    }

    /// Autorise `path` sans preuve de PIN, pour les tests de l'agent.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue.
    #[cfg(any(test, feature = "test-util"))]
    pub fn allow_folder_for_tests(&mut self, path: &str) -> Result<(), StorageError> {
        self.connection.execute(
            "INSERT INTO allowed_folders (path, added_at_ms) VALUES (?1, 0)",
            params![path],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection;
    use crate::profile_store::MIGRATIONS;
    use crate::profile_store::tests::now;
    use crate::registry::tests::{melvyn, unlocked_melvyn};

    const DOCUMENTS: &str = r"C:\Users\Melvyn\Documents";

    fn store_with(paths: &[&str]) -> ProfileStore {
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        store.owner = Some(melvyn());
        for path in paths {
            store
                .allow_folder(&unlocked_melvyn(), path, &[], now())
                .expect("dossier autorisé");
        }
        store
    }

    fn paths(store: &ProfileStore) -> Vec<String> {
        let folders = store.allowed_folders().expect("liste lue");
        folders.into_iter().map(|folder| folder.path).collect()
    }

    #[test]
    fn should_allow_no_folder_when_profile_is_new() {
        // Act
        let store = store_with(&[]);

        // Assert
        assert!(paths(&store).is_empty());
    }

    #[test]
    fn should_list_folder_when_allowed() {
        // Act
        let store = store_with(&[DOCUMENTS]);

        // Assert
        assert_eq!(paths(&store), [DOCUMENTS]);
    }

    #[test]
    fn should_forget_folder_when_forbidden() {
        // Arrange
        let mut store = store_with(&[DOCUMENTS, r"D:\Photos"]);
        let id = store.allowed_folders().expect("liste lue")[0].id;

        // Act
        store
            .forbid_folder(&unlocked_melvyn(), id)
            .expect("dossier retiré");

        // Assert
        assert_eq!(paths(&store), [r"D:\Photos"]);
    }

    #[test]
    fn should_refuse_folder_when_proof_is_for_another_profile() {
        // Arrange
        let mut store = store_with(&[]);
        store.owner = Some("maman".parse().expect("identifiant valide"));

        // Act
        let refused = store.allow_folder(&unlocked_melvyn(), DOCUMENTS, &[], now());

        // Assert
        assert!(matches!(refused, Err(StorageError::ProfileMismatch)));
    }

    #[test]
    fn should_keep_folder_when_removal_proof_is_for_another_profile() {
        // Arrange
        let mut store = store_with(&[DOCUMENTS]);
        let id = store.allowed_folders().expect("liste lue")[0].id;
        store.owner = Some("maman".parse().expect("identifiant valide"));

        // Act
        let refused = store.forbid_folder(&unlocked_melvyn(), id);

        // Assert
        assert!(matches!(refused, Err(StorageError::ProfileMismatch)));
        assert_eq!(paths(&store), [DOCUMENTS]);
    }

    #[test]
    fn should_keep_absorbed_folder_when_parent_is_not_saved() {
        // Arrange
        let mut store = store_with(&[r"D:\Photos", DOCUMENTS]);
        let absorbed = store.allowed_folders().expect("liste lue")[0].id;

        // Act
        let refused = store.allow_folder(&unlocked_melvyn(), r"D:\Photos", &[absorbed], now());

        // Assert
        assert!(refused.is_err());
        assert_eq!(paths(&store), [DOCUMENTS, r"D:\Photos"]);
    }

    #[test]
    fn should_hide_path_when_debugged() {
        // Arrange
        let folder = AllowedFolder {
            id: 1,
            path: DOCUMENTS.to_owned(),
        };

        // Act
        let text = format!("{folder:?}");

        // Assert
        assert!(!text.contains("Documents"));
    }

    #[test]
    fn should_allow_no_folder_when_profile_migrated_from_v7() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        let path = dir.path().join("melvyn.sqlite");
        drop(connection::open_file(&path, &MIGRATIONS[..7]).expect("base v7"));

        // Act
        let connection = connection::open_file(&path, MIGRATIONS).expect("base migrée");

        // Assert
        let store = ProfileStore {
            connection,
            owner: None,
        };
        assert!(paths(&store).is_empty());
    }
}
