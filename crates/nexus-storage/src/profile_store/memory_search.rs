//! Recherche dans la mémoire à long terme, accents ignorés (FTS5).

use rusqlite::params;

use super::ProfileStore;
use super::memory::{Memory, MemoryId};
use crate::convert::from_millis;
use crate::error::StorageError;
use crate::fts::fts_query;

impl ProfileStore {
    /// Cherche les souvenirs qui contiennent tous les mots de `query`, accents ignorés, du plus
    /// pertinent au moins pertinent.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue ou contient une valeur invalide.
    pub fn search_memories(&self, query: &str, limit: u32) -> Result<Vec<Memory>, StorageError> {
        let Some(query) = fts_query(query) else {
            return Ok(Vec::new());
        };
        let mut statement = self.connection.prepare(
            "SELECT m.id, m.content, m.created_at_ms, m.updated_at_ms FROM memories_fts \
             JOIN memories m ON m.id = memories_fts.rowid \
             WHERE memories_fts MATCH ?1 ORDER BY rank LIMIT ?2",
        )?;
        let rows = statement.query_map(params![query, i64::from(limit)], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?;
        rows.map(|row| {
            let (id, content, created_ms, updated_ms): (i64, String, i64, i64) = row?;
            Ok(Memory {
                id: MemoryId(id),
                content,
                created_at: from_millis(created_ms)?,
                updated_at: from_millis(updated_ms)?,
            })
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_store::memory::tests::store_remembering;
    use crate::profile_store::tests::now;

    fn found_count(store: &ProfileStore, query: &str) -> usize {
        store
            .search_memories(query, 10)
            .expect("recherche faite")
            .len()
    }

    #[test]
    fn should_find_memory_when_searching_without_accent() {
        // Arrange
        let (store, _id) = store_remembering("Melvyn préfère le thé");

        // Act
        let count = found_count(&store, "prefere the");

        // Assert
        assert_eq!(count, 1);
    }

    #[test]
    fn should_find_new_content_when_memory_updated() {
        // Arrange
        let (mut store, id) = store_remembering("rendez-vous lundi");
        store
            .update_memory(id, "rendez-vous mardi", now())
            .expect("souvenir corrigé");

        // Act
        let count = found_count(&store, "mardi");

        // Assert
        assert_eq!(count, 1);
    }

    #[test]
    fn should_not_find_old_content_when_memory_updated() {
        // Arrange
        let (mut store, id) = store_remembering("rendez-vous lundi");
        store
            .update_memory(id, "rendez-vous mardi", now())
            .expect("souvenir corrigé");

        // Act
        let count = found_count(&store, "lundi");

        // Assert
        assert_eq!(count, 0);
    }

    #[test]
    fn should_not_find_memory_when_forgotten() {
        // Arrange
        let (mut store, id) = store_remembering("code du portail");
        store.forget(id).expect("souvenir oublié");

        // Act
        let count = found_count(&store, "portail");

        // Assert
        assert_eq!(count, 0);
    }

    #[test]
    fn should_return_empty_when_query_blank() {
        // Arrange
        let (store, _id) = store_remembering("code du portail");

        // Act
        let count = found_count(&store, " ");

        // Assert
        assert_eq!(count, 0);
    }

    #[test]
    fn should_limit_results_when_many_match() {
        // Arrange
        let (mut store, _id) = store_remembering("chat noir");
        store.remember("chat roux", now()).expect("souvenir retenu");

        // Act
        let results = store.search_memories("chat", 1).expect("recherche faite");

        // Assert
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn should_not_fail_when_query_has_fts_syntax() {
        // Arrange
        let (store, _id) = store_remembering("chat noir");

        // Act
        let result = store.search_memories("\"chat\" NOT (noir*", 10);

        // Assert
        assert!(result.is_ok());
    }
    #[test]
    fn should_not_fail_when_query_is_only_punctuation() {
        // Arrange
        let (store, _id) = store_remembering("chat noir");

        // Act
        let result = store.search_memories("- \"\"", 10);

        // Assert
        assert!(result.is_ok());
    }
}
