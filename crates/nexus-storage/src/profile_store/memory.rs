//! Mémoire à long terme : souvenirs modifiables et cherchables sans accents.
//!
//! Oublier supprime réellement le souvenir, y compris sur le disque (`secure_delete`) et dans
//! l'index de recherche ; l'audit ne garde que le nom de l'outil. Les messages, eux, restent
//! en ajout seul : un fait dit dans une conversation n'en est pas effacé.

use std::fmt;

use jiff::Timestamp;
use rusqlite::params;

use super::ProfileStore;
use crate::convert::to_millis;
use crate::error::StorageError;

/// Identifiant d'un souvenir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MemoryId(pub(super) i64);

/// Souvenir relu.
#[derive(Clone, PartialEq, Eq)]
pub struct Memory {
    pub id: MemoryId,
    pub content: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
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
    /// Retient un souvenir.
    ///
    /// # Errors
    ///
    /// [`StorageError::EmptyMemory`] si le contenu est vide.
    pub fn remember(&mut self, content: &str, now: Timestamp) -> Result<MemoryId, StorageError> {
        ensure_not_blank(content)?;
        self.connection.execute(
            "INSERT INTO memories (content, created_at_ms, updated_at_ms) VALUES (?1, ?2, ?2)",
            params![content, to_millis(now)],
        )?;
        Ok(MemoryId(self.connection.last_insert_rowid()))
    }

    /// Corrige un souvenir.
    ///
    /// # Errors
    ///
    /// [`StorageError::EmptyMemory`] si le contenu est vide, [`StorageError::MemoryNotFound`] si
    /// le souvenir n'existe pas.
    pub fn update_memory(
        &mut self,
        id: MemoryId,
        content: &str,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        ensure_not_blank(content)?;
        let changed = self.connection.execute(
            "UPDATE memories SET content = ?2, updated_at_ms = ?3 WHERE id = ?1",
            params![id.0, content, to_millis(now)],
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
        let id = store.remember(content, now()).expect("souvenir retenu");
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
    fn should_reject_memory_when_content_blank() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        let result = store.remember("   ", now());

        // Assert
        assert!(matches!(result, Err(StorageError::EmptyMemory)));
    }

    #[test]
    fn should_reject_update_when_content_blank() {
        // Arrange
        let (mut store, id) = store_remembering("code du portail");

        // Act
        let result = store.update_memory(id, " ", now());

        // Assert
        assert!(matches!(result, Err(StorageError::EmptyMemory)));
    }

    #[test]
    fn should_return_not_found_when_updating_missing_memory() {
        // Arrange
        let (mut store, id) = store_remembering("code du portail");
        store.forget(id).expect("souvenir oublié");

        // Act
        let result = store.update_memory(id, "autre", now());

        // Assert
        assert!(matches!(result, Err(StorageError::MemoryNotFound)));
    }
}
