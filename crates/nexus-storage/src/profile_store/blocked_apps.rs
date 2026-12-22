//! Applications que le profil interdit à NEXUS d'ouvrir (ADR-0017). Aucune au départ.

use std::fmt;

use jiff::Timestamp;
use rusqlite::params;

use super::ProfileStore;
use crate::convert::to_millis;
use crate::error::StorageError;
use crate::registry::UnlockedProfile;

/// Application bloquée. `Debug` ne la nomme pas : ce qui est installé est personnel.
#[derive(Clone, PartialEq, Eq)]
pub struct BlockedApp {
    /// Identifiant de l'application pour Windows.
    pub id: String,
    /// Nom que Windows lui donnait au moment du choix.
    pub name: String,
}

impl fmt::Debug for BlockedApp {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("BlockedApp").finish_non_exhaustive()
    }
}

impl ProfileStore {
    /// Applications bloquées, par nom.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue.
    pub fn blocked_apps(&self) -> Result<Vec<BlockedApp>, StorageError> {
        let mut statement = self
            .connection
            .prepare("SELECT app_id, name FROM blocked_apps ORDER BY name, app_id")?;
        let rows = statement.query_map([], |row| {
            Ok(BlockedApp {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Remplace d'un seul bloc la liste des applications bloquées. `proof` atteste que le PIN de
    /// ce profil vient d'être redemandé.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileMismatch`] si `proof` est celle d'un autre profil, [`StorageError`]
    /// si la base échoue ; l'ancienne liste est alors gardée.
    pub fn replace_blocked_apps(
        &mut self,
        proof: &UnlockedProfile,
        apps: &[BlockedApp],
        now: Timestamp,
    ) -> Result<(), StorageError> {
        if self.owner.as_ref() != Some(proof.id()) {
            return Err(StorageError::ProfileMismatch);
        }
        let transaction = self.connection.transaction()?;
        transaction.execute("DELETE FROM blocked_apps", [])?;
        {
            let mut insert = transaction.prepare(
                "INSERT INTO blocked_apps (app_id, name, added_at_ms) VALUES (?1, ?2, ?3)",
            )?;
            for app in apps {
                insert.execute(params![app.id, app.name, to_millis(now)])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// Bloque une application sans PIN, pour les tests des crates qui lisent la liste.
    ///
    /// # Panics
    ///
    /// Si la base refuse l'écriture.
    #[cfg(any(test, feature = "test-util"))]
    #[allow(clippy::expect_used)]
    pub fn block_app_for_tests(&mut self, id: &str, name: &str) {
        self.connection
            .execute(
                "INSERT INTO blocked_apps (app_id, name, added_at_ms) VALUES (?1, ?2, 0)",
                params![id, name],
            )
            .expect("application bloquée");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_store::tests::now;
    use crate::registry::tests::{melvyn, unlocked_melvyn};

    fn app(id: &str, name: &str) -> BlockedApp {
        BlockedApp {
            id: id.to_owned(),
            name: name.to_owned(),
        }
    }

    fn store_with(apps: &[BlockedApp]) -> ProfileStore {
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        store.owner = Some(melvyn());
        store
            .replace_blocked_apps(&unlocked_melvyn(), apps, now())
            .expect("liste enregistrée");
        store
    }

    #[test]
    fn should_block_nothing_when_profile_is_new() {
        // Arrange
        let store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        let blocked = store.blocked_apps().expect("liste lue");

        // Assert
        assert!(blocked.is_empty());
    }

    #[test]
    fn should_refuse_list_when_proof_is_for_another_profile() {
        // Arrange
        let mut store = store_with(&[]);
        store.owner = Some("maman".parse().expect("identifiant valide"));

        // Act
        let refused = store.replace_blocked_apps(&unlocked_melvyn(), &[], now());

        // Assert
        assert!(matches!(refused, Err(StorageError::ProfileMismatch)));
    }

    #[test]
    fn should_forget_previous_apps_when_list_replaced() {
        // Arrange
        let mut store = store_with(&[app("spotify", "Spotify")]);

        // Act
        store
            .replace_blocked_apps(&unlocked_melvyn(), &[app("calc", "Calculatrice")], now())
            .expect("liste enregistrée");

        // Assert
        assert_eq!(
            store.blocked_apps().expect("liste lue"),
            [app("calc", "Calculatrice")]
        );
    }

    #[test]
    fn should_keep_previous_list_when_replacement_fails() {
        // Arrange
        let mut store = store_with(&[app("spotify", "Spotify")]);
        let duplicated = [app("calc", "Calculatrice"), app("calc", "Calculatrice")];

        // Act
        let replaced = store.replace_blocked_apps(&unlocked_melvyn(), &duplicated, now());

        // Assert
        assert!(replaced.is_err());
        assert_eq!(
            store.blocked_apps().expect("liste lue"),
            [app("spotify", "Spotify")]
        );
    }
}
