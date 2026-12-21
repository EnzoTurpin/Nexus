//! Notes du profil (ADR-0016) : textes libres, modifiables et supprimables.
//!
//! Supprimer une note l'efface de la base, dont les pages libérées sont écrasées
//! (`secure_delete`), et de l'index de recherche. Le journal WAL peut garder l'ancienne page
//! jusqu'au prochain point de contrôle. L'index est en `secure-delete` : un texte modifié en
//! disparaît aussi. Les conversations qui ont cité la note la gardent. Modifier et supprimer se font seulement si
//! la note vaut encore le texte montré à l'utilisateur : ce qu'il a confirmé est ce qui change.

use std::fmt;

use jiff::Timestamp;
use rusqlite::{OptionalExtension, Row, params};

use super::ProfileStore;
use crate::convert::{from_millis, to_millis};
use crate::error::StorageError;

/// Identifiant d'une note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoteId(i64);

impl NoteId {
    /// Identifiant tel que l'agent le transmet au modèle, puis le relit dans un appel d'outil.
    #[must_use]
    pub const fn from_raw(raw: i64) -> Self {
        Self(raw)
    }

    /// Valeur brute de l'identifiant.
    #[must_use]
    pub const fn as_i64(self) -> i64 {
        self.0
    }
}

/// Note relue.
#[derive(Clone, PartialEq, Eq)]
pub struct Note {
    pub id: NoteId,
    pub body: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl fmt::Debug for Note {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Note")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// Colonnes lues par [`note_from_row`], dans cet ordre.
pub(super) const NOTE_COLUMNS: &str = "n.id, n.body, n.created_at_ms, n.updated_at_ms";

/// Note d'une ligne qui porte [`NOTE_COLUMNS`].
pub(super) fn note_from_row(row: &Row<'_>) -> Result<Note, StorageError> {
    Ok(Note {
        id: NoteId(row.get(0)?),
        body: row.get(1)?,
        created_at: from_millis(row.get(2)?)?,
        updated_at: from_millis(row.get(3)?)?,
    })
}

impl ProfileStore {
    /// Note d'identifiant `id`.
    ///
    /// # Errors
    ///
    /// [`StorageError::NoteNotFound`] si aucune note ne porte cet identifiant.
    pub fn note(&self, id: NoteId) -> Result<Note, StorageError> {
        let sql = format!("SELECT {NOTE_COLUMNS} FROM notes n WHERE n.id = ?1");
        self.connection
            .query_row(&sql, [id.0], |row| Ok(note_from_row(row)))
            .optional()?
            .ok_or(StorageError::NoteNotFound)?
    }

    /// Écrit une nouvelle note.
    ///
    /// # Errors
    ///
    /// [`StorageError::EmptyNote`] si le texte est vide.
    pub fn create_note(&mut self, body: &str, now: Timestamp) -> Result<NoteId, StorageError> {
        ensure_not_blank(body)?;
        self.connection.execute(
            "INSERT INTO notes (body, created_at_ms, updated_at_ms) VALUES (?1, ?2, ?2)",
            params![body, to_millis(now)],
        )?;
        Ok(NoteId(self.connection.last_insert_rowid()))
    }

    /// Remplace le texte de la note `id` par `body`, s'il vaut encore `expected`.
    ///
    /// # Errors
    ///
    /// [`StorageError::EmptyNote`] si le texte est vide, [`StorageError::NoteChanged`] si la
    /// note a changé, [`StorageError::NoteNotFound`] si elle n'existe plus.
    pub fn update_note_if_unchanged(
        &mut self,
        id: NoteId,
        expected: &str,
        body: &str,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        ensure_not_blank(body)?;
        self.ensure_note_unchanged(id, expected)?;
        self.connection.execute(
            "UPDATE notes SET body = ?2, updated_at_ms = ?3 WHERE id = ?1",
            params![id.0, body, to_millis(now)],
        )?;
        Ok(())
    }

    /// Supprime la note `id`, si elle vaut encore `expected`.
    ///
    /// # Errors
    ///
    /// [`StorageError::NoteChanged`] si la note a changé, [`StorageError::NoteNotFound`] si
    /// elle n'existe plus.
    pub fn delete_note_if_unchanged(
        &mut self,
        id: NoteId,
        expected: &str,
    ) -> Result<(), StorageError> {
        self.ensure_note_unchanged(id, expected)?;
        self.connection
            .execute("DELETE FROM notes WHERE id = ?1", [id.0])?;
        // Fusionne les segments de l'index : l'ancien texte n'y survit pas à la suppression.
        self.connection
            .execute("INSERT INTO notes_fts (notes_fts) VALUES ('optimize')", [])?;
        Ok(())
    }

    // `&mut self` garde la connexion pendant la lecture et l'écriture : rien ne peut s'intercaler.
    fn ensure_note_unchanged(&self, id: NoteId, expected: &str) -> Result<(), StorageError> {
        if self.note(id)?.body != expected {
            return Err(StorageError::NoteChanged);
        }
        Ok(())
    }
}

fn ensure_not_blank(body: &str) -> Result<(), StorageError> {
    if body.trim().is_empty() {
        return Err(StorageError::EmptyNote);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::profile_store::tests::now;

    pub(crate) fn store_with_note(body: &str) -> (ProfileStore, NoteId) {
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        let id = store.create_note(body, now()).expect("note écrite");
        (store, id)
    }

    #[test]
    fn should_read_note_when_created() {
        // Arrange
        let (store, id) = store_with_note("liste des courses : pain, lait");

        // Act
        let note = store.note(id).expect("note lue");

        // Assert
        assert_eq!(note.body, "liste des courses : pain, lait");
    }

    #[test]
    fn should_reject_note_when_body_blank() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        let result = store.create_note("  ", now());

        // Assert
        assert!(matches!(result, Err(StorageError::EmptyNote)));
    }

    #[test]
    fn should_update_note_when_unchanged_since_shown() {
        // Arrange
        let (mut store, id) = store_with_note("pain");

        // Act
        store
            .update_note_if_unchanged(id, "pain", "pain, lait", now())
            .expect("note modifiée");

        // Assert
        assert_eq!(store.note(id).expect("note lue").body, "pain, lait");
    }

    #[test]
    fn should_refuse_update_when_note_changed_since_shown() {
        // Arrange
        let (mut store, id) = store_with_note("pain");

        // Act
        let result = store.update_note_if_unchanged(id, "beurre", "pain, lait", now());

        // Assert
        assert!(matches!(result, Err(StorageError::NoteChanged)));
    }

    #[test]
    fn should_reject_update_when_body_blank() {
        // Arrange
        let (mut store, id) = store_with_note("pain");

        // Act
        let result = store.update_note_if_unchanged(id, "pain", " ", now());

        // Assert
        assert!(matches!(result, Err(StorageError::EmptyNote)));
    }

    #[test]
    fn should_forget_note_when_deleted_unchanged() {
        // Arrange
        let (mut store, id) = store_with_note("pain");

        // Act
        store
            .delete_note_if_unchanged(id, "pain")
            .expect("note supprimée");

        // Assert
        assert!(matches!(store.note(id), Err(StorageError::NoteNotFound)));
    }

    #[test]
    fn should_refuse_delete_when_note_changed_since_shown() {
        // Arrange
        let (mut store, id) = store_with_note("pain");

        // Act
        let result = store.delete_note_if_unchanged(id, "lait");

        // Assert
        assert!(matches!(result, Err(StorageError::NoteChanged)));
    }

    #[test]
    fn should_return_not_found_when_note_missing() {
        // Arrange
        let store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        let result = store.note(NoteId::from_raw(7));

        // Assert
        assert!(matches!(result, Err(StorageError::NoteNotFound)));
    }

    #[test]
    fn should_hide_body_when_note_formatted_for_debug() {
        // Arrange
        let (store, id) = store_with_note("code secret");

        // Act
        let shown = format!("{:?}", store.note(id).expect("note lue"));

        // Assert
        assert!(!shown.contains("secret"));
    }
}
