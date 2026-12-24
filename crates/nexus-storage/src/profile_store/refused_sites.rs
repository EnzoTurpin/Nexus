//! Sites où ce profil interdit à NEXUS d'agir au clavier et à la souris (ADR-0023, D7).

use jiff::Timestamp;
use rusqlite::params;

use super::ProfileStore;
use crate::convert::to_millis;
use crate::error::StorageError;
use crate::registry::UnlockedProfile;

impl ProfileStore {
    /// Sites refusés, par nom.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue.
    pub fn refused_sites(&self) -> Result<Vec<String>, StorageError> {
        let mut statement = self
            .connection
            .prepare("SELECT site FROM refused_sites ORDER BY site")?;
        let rows = statement.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Remplace d'un seul bloc les sites refusés. `proof` atteste que le PIN de ce profil vient d'être
    /// redemandé.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileMismatch`] si `proof` est celle d'un autre profil, [`StorageError`] si la base
    /// échoue ; l'ancienne liste est alors gardée.
    pub fn replace_refused_sites(
        &mut self,
        proof: &UnlockedProfile,
        sites: &[String],
        now: Timestamp,
    ) -> Result<(), StorageError> {
        self.check_owner(proof)?;
        let transaction = self.connection.transaction()?;
        transaction.execute("DELETE FROM refused_sites", [])?;
        for site in sites {
            transaction.execute(
                "INSERT INTO refused_sites (site, added_at_ms) VALUES (?1, ?2)",
                params![site, to_millis(now)],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Refuse un site sans PIN, pour les tests des crates qui lisent la liste.
    ///
    /// # Panics
    ///
    /// Si la base refuse l'écriture.
    #[cfg(any(test, feature = "test-util"))]
    #[allow(clippy::expect_used)]
    pub fn refuse_site_for_tests(&mut self, site: &str) {
        self.connection
            .execute("INSERT INTO refused_sites VALUES (?1, 0)", [site])
            .expect("site refusé");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_store::tests::now;
    use crate::registry::tests::{melvyn, unlocked_melvyn};

    fn sites(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.to_owned()).collect()
    }

    fn store() -> ProfileStore {
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        store.owner = Some(melvyn());
        store
    }

    #[test]
    fn should_replace_whole_list_when_saved_again() {
        // Arrange
        let mut store = store();
        store
            .replace_refused_sites(&unlocked_melvyn(), &sites(&["a.fr"]), now())
            .expect("liste enregistrée");

        // Act
        store
            .replace_refused_sites(&unlocked_melvyn(), &sites(&["c.fr", "b.fr"]), now())
            .expect("liste enregistrée");

        // Assert
        assert_eq!(
            store.refused_sites().expect("liste lue"),
            sites(&["b.fr", "c.fr"])
        );
    }

    #[test]
    fn should_keep_list_when_a_site_is_refused_by_the_database() {
        // Arrange
        let mut store = store();
        store.refuse_site_for_tests("a.fr");

        // Act
        let saved = store.replace_refused_sites(&unlocked_melvyn(), &sites(&["b.fr", ""]), now());

        // Assert
        assert!(saved.is_err());
        assert_eq!(store.refused_sites().expect("liste lue"), sites(&["a.fr"]));
    }

    #[test]
    fn should_refuse_change_when_proof_is_for_another_profile() {
        // Arrange : une base sans propriétaire n'est celle de personne.
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        let saved = store.replace_refused_sites(&unlocked_melvyn(), &sites(&["a.fr"]), now());

        // Assert
        assert!(matches!(saved, Err(StorageError::ProfileMismatch)));
    }
}
