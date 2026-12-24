//! Mémoire à long terme : souvenirs modifiables et cherchables sans accents.
//!
//! Oublier supprime le souvenir de la base, dont les pages libérées sont écrasées
//! (`secure_delete`), et de l'index de recherche. Le journal WAL peut garder l'ancienne page
//! jusqu'au prochain point de contrôle ; l'audit ne garde que le nom de l'outil. Les messages, eux, restent
//! en ajout seul : un fait dit dans une conversation n'en est pas effacé.

use std::fmt;

use jiff::Timestamp;
use rusqlite::{OptionalExtension, params};

use super::ProfileStore;
use super::memory_source::{COLUMNS, MemoryRow, MemorySource};
use crate::convert::to_millis;
use crate::error::StorageError;

/// Identifiant d'un souvenir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MemoryId(pub(super) i64);

impl MemoryId {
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

/// Souvenir relu.
#[derive(Clone, PartialEq, Eq)]
pub struct Memory {
    pub id: MemoryId,
    pub content: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub source: MemorySource,
}

impl fmt::Debug for Memory {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Memory")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl ProfileStore {
    /// Souvenir d'identifiant `id`.
    ///
    /// # Errors
    ///
    /// [`StorageError::MemoryNotFound`] si aucun souvenir ne porte cet identifiant.
    pub fn memory(&self, id: MemoryId) -> Result<Memory, StorageError> {
        let sql = format!("SELECT {COLUMNS} FROM memories m WHERE m.id = ?1");
        self.connection
            .query_row(&sql, [id.0], MemoryRow::read)
            .optional()?
            .ok_or(StorageError::MemoryNotFound)?
            .into_memory()
    }

    /// Retient un souvenir, écrit d'après `source`.
    ///
    /// # Errors
    ///
    /// [`StorageError::EmptyMemory`] si le contenu est vide.
    pub fn remember(
        &mut self,
        content: &str,
        source: MemorySource,
        now: Timestamp,
    ) -> Result<MemoryId, StorageError> {
        ensure_not_blank(content)?;
        let source = self.inherited(content, source)?;
        self.connection.execute(
            "INSERT INTO memories (content, created_at_ms, updated_at_ms, writer, after_file, \
             after_web, after_screen) VALUES (?1, ?2, ?2, ?3, ?4, ?5, ?6)",
            params![
                content,
                to_millis(now),
                source.writer.as_code(),
                source.outside.file,
                source.outside.web,
                source.outside.screen
            ],
        )?;
        Ok(MemoryId(self.connection.last_insert_rowid()))
    }

    /// Corrige un souvenir. Réécrit par NEXUS, il garde la marque des contenus extérieurs d'où son texte a
    /// pu venir ; réécrit par la personne, il la perd.
    ///
    /// # Errors
    ///
    /// [`StorageError::EmptyMemory`] si le contenu est vide, [`StorageError::MemoryNotFound`] si
    /// le souvenir n'existe pas.
    pub fn update_memory(
        &mut self,
        id: MemoryId,
        content: &str,
        source: MemorySource,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        ensure_not_blank(content)?;
        let source = self.inherited(content, source)?;
        let changed = self.connection.execute(
            "UPDATE memories SET content = ?2, updated_at_ms = ?3, \
             writer = CASE WHEN writer IS NULL AND ?4 IS NOT 'user' THEN NULL ELSE ?4 END, \
             after_file = (after_file AND ?4 IS NOT 'user') OR ?5, \
             after_web = (after_web AND ?4 IS NOT 'user') OR ?6, \
             after_screen = (after_screen AND ?4 IS NOT 'user') OR ?7 WHERE id = ?1",
            params![
                id.0,
                content,
                to_millis(now),
                source.writer.as_code(),
                source.outside.file,
                source.outside.web,
                source.outside.screen
            ],
        )?;
        found(changed)
    }

    /// Oublie un souvenir : il est supprimé.
    ///
    /// # Errors
    ///
    /// [`StorageError::MemoryNotFound`] si le souvenir n'existe pas.
    pub fn forget(&mut self, id: MemoryId) -> Result<(), StorageError> {
        let changed = self
            .connection
            .execute("DELETE FROM memories WHERE id = ?1", [id.0])?;
        found(changed)?;
        // Fusionne les segments de l'index : l'ancien texte n'y survit pas à l'oubli.
        self.connection.execute(
            "INSERT INTO memories_fts (memories_fts) VALUES ('optimize')",
            [],
        )?;
        Ok(())
    }
}

fn ensure_not_blank(content: &str) -> Result<(), StorageError> {
    if content.trim().is_empty() {
        return Err(StorageError::EmptyMemory);
    }
    Ok(())
}

fn found(changed: usize) -> Result<(), StorageError> {
    if changed == 0 {
        return Err(StorageError::MemoryNotFound);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::profile_store::tests::now;

    pub(crate) fn store_remembering(content: &str) -> (ProfileStore, MemoryId) {
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        let id = store
            .remember(content, MemorySource::default(), now())
            .expect("souvenir retenu");
        (store, id)
    }

    #[test]
    fn should_return_not_found_when_forgetting_missing_memory() {
        // Arrange
        let (mut store, id) = store_remembering("code du portail");
        store.forget(id).expect("souvenir oublié");

        // Act
        let result = store.forget(id);

        // Assert
        assert!(matches!(result, Err(StorageError::MemoryNotFound)));
    }

    #[test]
    fn should_round_trip_raw_id_when_memory_id_converted() {
        // Arrange
        let id = MemoryId::from_raw(42);

        // Act
        let raw = id.as_i64();

        // Assert
        assert_eq!(raw, 42);
    }

    #[test]
    fn should_return_memory_when_reading_existing_id() {
        // Arrange
        let (store, id) = store_remembering("code du portail : 1234");

        // Act
        let memory = store.memory(id).expect("souvenir lu");

        // Assert
        assert_eq!(memory.content, "code du portail : 1234");
    }

    #[test]
    fn should_return_not_found_when_reading_missing_memory() {
        // Arrange
        let store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        let result = store.memory(MemoryId::from_raw(7));

        // Assert
        assert!(matches!(result, Err(StorageError::MemoryNotFound)));
    }

    #[test]
    fn should_reject_memory_when_content_blank() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        let result = store.remember("   ", MemorySource::default(), now());

        // Assert
        assert!(matches!(result, Err(StorageError::EmptyMemory)));
    }

    #[test]
    fn should_reject_update_when_content_blank() {
        // Arrange
        let (mut store, id) = store_remembering("code du portail");

        // Act
        let result = store.update_memory(id, " ", MemorySource::default(), now());

        // Assert
        assert!(matches!(result, Err(StorageError::EmptyMemory)));
    }

    #[test]
    fn should_return_not_found_when_updating_missing_memory() {
        // Arrange
        let (mut store, id) = store_remembering("code du portail");
        store.forget(id).expect("souvenir oublié");

        // Act
        let result = store.update_memory(id, "autre", MemorySource::default(), now());

        // Assert
        assert!(matches!(result, Err(StorageError::MemoryNotFound)));
    }
}
