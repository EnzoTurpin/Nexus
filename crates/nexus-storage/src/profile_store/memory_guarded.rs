//! Modification et oubli d'un souvenir seulement s'il n'a pas changé depuis qu'il a été montré
//! à l'utilisateur : ce qu'il a confirmé est ce qui est modifié ou effacé.

use jiff::Timestamp;

use super::ProfileStore;
use super::memory::MemoryId;
use super::memory_source::MemorySource;
use crate::error::StorageError;

impl ProfileStore {
    /// Remplace le texte du souvenir `id` par `content`, s'il vaut encore `expected`.
    ///
    /// # Errors
    ///
    /// [`StorageError::MemoryChanged`] si le texte a changé, [`StorageError::MemoryNotFound`] si
    /// le souvenir n'existe plus, ou une erreur de [`ProfileStore::update_memory`].
    pub fn update_memory_if_unchanged(
        &mut self,
        id: MemoryId,
        expected: &str,
        content: &str,
        source: MemorySource,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        self.ensure_unchanged(id, expected)?;
        self.update_memory(id, content, source, now)
    }

    /// Oublie le souvenir `id`, s'il vaut encore `expected`.
    ///
    /// # Errors
    ///
    /// [`StorageError::MemoryChanged`] si le texte a changé, [`StorageError::MemoryNotFound`] si
    /// le souvenir n'existe plus, ou une erreur de [`ProfileStore::forget`].
    pub fn forget_if_unchanged(
        &mut self,
        id: MemoryId,
        expected: &str,
    ) -> Result<(), StorageError> {
        self.ensure_unchanged(id, expected)?;
        self.forget(id)
    }

    // `&mut self` garde la connexion pendant la lecture et l'écriture : rien ne peut s'intercaler.
    fn ensure_unchanged(&self, id: MemoryId, expected: &str) -> Result<(), StorageError> {
        if self.memory(id)?.content != expected {
            return Err(StorageError::MemoryChanged);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_store::memory::tests::store_remembering;
    use crate::profile_store::tests::now;

    #[test]
    fn should_update_memory_when_unchanged_since_read() {
        // Arrange
        let (mut store, id) = store_remembering("Le dentiste est mardi");

        // Act
        let result = store.update_memory_if_unchanged(
            id,
            "Le dentiste est mardi",
            "Le dentiste est jeudi",
            MemorySource::default(),
            now(),
        );

        // Assert
        assert!(result.is_ok());
        assert_eq!(
            store.memory(id).expect("souvenir lu").content,
            "Le dentiste est jeudi"
        );
    }

    #[test]
    fn should_report_changed_when_memory_updated_since_read() {
        // Arrange
        let (mut store, id) = store_remembering("Le dentiste est mardi");
        store
            .update_memory(id, "Le dentiste est lundi", MemorySource::default(), now())
            .expect("modifié");

        // Act
        let result = store.update_memory_if_unchanged(
            id,
            "Le dentiste est mardi",
            "Le dentiste est jeudi",
            MemorySource::default(),
            now(),
        );

        // Assert
        assert!(matches!(result, Err(StorageError::MemoryChanged)));
        assert_eq!(
            store.memory(id).expect("souvenir lu").content,
            "Le dentiste est lundi"
        );
    }

    #[test]
    fn should_report_not_found_when_memory_forgotten_since_read() {
        // Arrange
        let (mut store, id) = store_remembering("Le dentiste est mardi");
        store.forget(id).expect("oublié");

        // Act
        let result = store.forget_if_unchanged(id, "Le dentiste est mardi");

        // Assert
        assert!(matches!(result, Err(StorageError::MemoryNotFound)));
    }

    #[test]
    fn should_forget_memory_when_unchanged_since_read() {
        // Arrange
        let (mut store, id) = store_remembering("Code du portail : 1234");

        // Act
        let result = store.forget_if_unchanged(id, "Code du portail : 1234");

        // Assert
        assert!(result.is_ok());
        assert!(matches!(
            store.memory(id),
            Err(StorageError::MemoryNotFound)
        ));
    }

    #[test]
    fn should_report_changed_when_forgetting_updated_memory() {
        // Arrange
        let (mut store, id) = store_remembering("Code du portail : 1234");
        store
            .update_memory(id, "Code du portail : 5678", MemorySource::default(), now())
            .expect("modifié");

        // Act
        let result = store.forget_if_unchanged(id, "Code du portail : 1234");

        // Assert
        assert!(matches!(result, Err(StorageError::MemoryChanged)));
        assert!(store.memory(id).is_ok());
    }
}
