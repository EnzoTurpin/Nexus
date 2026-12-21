//! Lecture des notes : recherche sans accents (FTS5), ou les plus récentes.

use rusqlite::params;

use super::ProfileStore;
use super::notes::{NOTE_COLUMNS, Note, note_from_row};
use crate::error::StorageError;
use crate::fts::fts_query;

impl ProfileStore {
    /// Notes qui contiennent tous les mots de `query`, accents ignorés, de la plus pertinente à
    /// la moins pertinente.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue ou contient une valeur invalide.
    pub fn search_notes(&self, query: &str, limit: u32) -> Result<Vec<Note>, StorageError> {
        let Some(query) = fts_query(query) else {
            return Ok(Vec::new());
        };
        let sql = format!(
            "SELECT {NOTE_COLUMNS} FROM notes_fts JOIN notes n ON n.id = notes_fts.rowid \
             WHERE notes_fts MATCH ?1 ORDER BY rank LIMIT ?2"
        );
        self.notes_of(&sql, params![query, i64::from(limit)])
    }

    /// Les `limit` notes modifiées le plus récemment, de la plus récente à la plus ancienne.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue ou contient une valeur invalide.
    pub fn recent_notes(&self, limit: u32) -> Result<Vec<Note>, StorageError> {
        let sql = format!(
            "SELECT {NOTE_COLUMNS} FROM notes n ORDER BY n.updated_at_ms DESC, n.id DESC LIMIT ?1"
        );
        self.notes_of(&sql, params![i64::from(limit)])
    }

    fn notes_of(
        &self,
        sql: &str,
        arguments: impl rusqlite::Params,
    ) -> Result<Vec<Note>, StorageError> {
        let mut statement = self.connection.prepare(sql)?;
        let rows = statement.query_map(arguments, |row| Ok(note_from_row(row)))?;
        rows.map(|row| row?).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_store::notes::tests::store_with_note;
    use crate::profile_store::tests::now;

    fn bodies(notes: &[Note]) -> Vec<&str> {
        notes.iter().map(|note| note.body.as_str()).collect()
    }

    #[test]
    fn should_find_note_when_searching_without_accent() {
        // Arrange
        let (store, _id) = store_with_note("Idées de cadeaux : écharpe");

        // Act
        let found = store
            .search_notes("idees echarpe", 10)
            .expect("recherche faite");

        // Assert
        assert_eq!(bodies(&found), ["Idées de cadeaux : écharpe"]);
    }

    #[test]
    fn should_not_find_old_body_when_note_updated() {
        // Arrange
        let (mut store, id) = store_with_note("rendez-vous lundi");
        store
            .update_note_if_unchanged(id, "rendez-vous lundi", "rendez-vous mardi", now())
            .expect("note modifiée");

        // Act
        let found = store.search_notes("lundi", 10).expect("recherche faite");

        // Assert
        assert!(found.is_empty());
    }

    #[test]
    fn should_not_find_note_when_deleted() {
        // Arrange
        let (mut store, id) = store_with_note("code du garage");
        store
            .delete_note_if_unchanged(id, "code du garage")
            .expect("note supprimée");

        // Act
        let found = store.search_notes("garage", 10).expect("recherche faite");

        // Assert
        assert!(found.is_empty());
    }

    #[test]
    fn should_list_most_recent_first_when_reading_recent_notes() {
        // Arrange
        let (mut store, _first) = store_with_note("première");
        let later = "2026-12-17T11:00:00Z".parse().expect("instant valide");
        store.create_note("seconde", later).expect("note écrite");

        // Act
        let recent = store.recent_notes(10).expect("notes lues");

        // Assert
        assert_eq!(bodies(&recent), ["seconde", "première"]);
    }

    #[test]
    fn should_stop_at_limit_when_reading_recent_notes() {
        // Arrange
        let (mut store, _first) = store_with_note("une");
        store.create_note("deux", now()).expect("note écrite");

        // Act
        let recent = store.recent_notes(1).expect("notes lues");

        // Assert
        assert_eq!(recent.len(), 1);
    }
}
