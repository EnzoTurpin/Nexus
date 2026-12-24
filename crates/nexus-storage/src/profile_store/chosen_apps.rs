//! Applications choisies par le profil : celles que NEXUS ne doit pas ouvrir (ADR-0017), et celles où il
//! peut agir au clavier et à la souris (ADR-0023). Aucune au départ.

use std::fmt;

use jiff::Timestamp;
use rusqlite::params;

use super::ProfileStore;
use crate::convert::to_millis;
use crate::error::StorageError;
use crate::registry::UnlockedProfile;

/// Liste d'applications d'un profil.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppList {
    /// NEXUS ne les ouvre pas.
    Blocked,
    /// NEXUS peut y agir au clavier et à la souris.
    Controlled,
}

impl AppList {
    const fn table(self) -> &'static str {
        match self {
            Self::Blocked => "blocked_apps",
            Self::Controlled => "controlled_apps",
        }
    }
}

/// Application choisie. `Debug` ne la nomme pas : ce qui est installé est personnel.
#[derive(Clone, PartialEq, Eq)]
pub struct ChosenApp {
    /// Identifiant de l'application pour Windows.
    pub id: String,
    /// Nom que Windows lui donnait au moment du choix.
    pub name: String,
}

impl fmt::Debug for ChosenApp {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("ChosenApp").finish_non_exhaustive()
    }
}

impl ProfileStore {
    /// Applications de `list`, par nom.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue.
    pub fn chosen_apps(&self, list: AppList) -> Result<Vec<ChosenApp>, StorageError> {
        let mut statement = self.connection.prepare(&format!(
            "SELECT app_id, name FROM {} ORDER BY name, app_id",
            list.table()
        ))?;
        let rows = statement.query_map([], |row| {
            Ok(ChosenApp {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Remplace d'un seul bloc les applications de `list`. `proof` atteste que le PIN de
    /// ce profil vient d'être redemandé.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileMismatch`] si `proof` est celle d'un autre profil, [`StorageError`]
    /// si la base échoue ; l'ancienne liste est alors gardée.
    pub fn replace_chosen_apps(
        &mut self,
        proof: &UnlockedProfile,
        list: AppList,
        apps: &[ChosenApp],
        now: Timestamp,
    ) -> Result<(), StorageError> {
        self.check_owner(proof)?;
        let transaction = self.connection.transaction()?;
        let table = list.table();
        transaction.execute(&format!("DELETE FROM {table}"), [])?;
        {
            let mut insert = transaction.prepare(&format!(
                "INSERT INTO {table} (app_id, name, added_at_ms) VALUES (?1, ?2, ?3)"
            ))?;
            for app in apps {
                insert.execute(params![app.id, app.name, to_millis(now)])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// Ajoute une application à `list` sans PIN, pour les tests des crates qui lisent la liste.
    ///
    /// # Panics
    ///
    /// Si la base refuse l'écriture.
    #[cfg(any(test, feature = "test-util"))]
    #[allow(clippy::expect_used)]
    pub fn choose_app_for_tests(&mut self, list: AppList, id: &str, name: &str) {
        self.connection
            .execute(
                &format!(
                    "INSERT INTO {} (app_id, name, added_at_ms) VALUES (?1, ?2, 0)",
                    list.table()
                ),
                params![id, name],
            )
            .expect("application ajoutée");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_store::tests::now;
    use crate::registry::tests::{melvyn, unlocked_melvyn};

    fn app(id: &str, name: &str) -> ChosenApp {
        ChosenApp {
            id: id.to_owned(),
            name: name.to_owned(),
        }
    }

    fn store_with(apps: &[ChosenApp]) -> ProfileStore {
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        store.owner = Some(melvyn());
        store
            .replace_chosen_apps(&unlocked_melvyn(), AppList::Blocked, apps, now())
            .expect("liste enregistrée");
        store
    }

    #[test]
    fn should_block_nothing_when_profile_is_new() {
        // Arrange
        let store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        let blocked = store.chosen_apps(AppList::Blocked).expect("liste lue");

        // Assert
        assert!(blocked.is_empty());
    }

    #[test]
    fn should_leave_other_list_empty_when_one_is_replaced() {
        // Arrange
        let mut store = store_with(&[]);

        // Act
        store
            .replace_chosen_apps(
                &unlocked_melvyn(),
                AppList::Controlled,
                &[app("notepad", "Bloc-notes")],
                now(),
            )
            .expect("liste enregistrée");

        // Assert
        let lists = [AppList::Blocked, AppList::Controlled]
            .map(|list| store.chosen_apps(list).expect("liste lue").len());
        assert_eq!(lists, [0, 1]);
    }

    #[test]
    fn should_refuse_list_when_proof_is_for_another_profile() {
        // Arrange
        let mut store = store_with(&[]);
        store.owner = Some("maman".parse().expect("identifiant valide"));

        // Act
        let refused = store.replace_chosen_apps(&unlocked_melvyn(), AppList::Blocked, &[], now());

        // Assert
        assert!(matches!(refused, Err(StorageError::ProfileMismatch)));
    }

    #[test]
    fn should_forget_previous_apps_when_list_replaced() {
        // Arrange
        let mut store = store_with(&[app("spotify", "Spotify")]);

        // Act
        store
            .replace_chosen_apps(
                &unlocked_melvyn(),
                AppList::Blocked,
                &[app("calc", "Calculatrice")],
                now(),
            )
            .expect("liste enregistrée");

        // Assert
        assert_eq!(
            store.chosen_apps(AppList::Blocked).expect("liste lue"),
            [app("calc", "Calculatrice")]
        );
    }

    #[test]
    fn should_keep_previous_list_when_replacement_fails() {
        // Arrange
        let mut store = store_with(&[app("spotify", "Spotify")]);
        let duplicated = [app("calc", "Calculatrice"), app("calc", "Calculatrice")];

        // Act
        let replaced =
            store.replace_chosen_apps(&unlocked_melvyn(), AppList::Blocked, &duplicated, now());

        // Assert
        assert!(replaced.is_err());
        assert_eq!(
            store.chosen_apps(AppList::Blocked).expect("liste lue"),
            [app("spotify", "Spotify")]
        );
    }
}
