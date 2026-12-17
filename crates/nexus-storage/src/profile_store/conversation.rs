//! Conversations : une seule ouverte à la fois ; l'archivage la ferme (ADR-0011).

use jiff::Timestamp;
use rusqlite::{OptionalExtension, TransactionBehavior, params};

use super::{Configuration, ConversationId, ProfileStore};
use crate::convert::to_millis;
use crate::error::StorageError;

impl ProfileStore {
    /// Ouvre une conversation, avec sa configuration de départ.
    ///
    /// # Errors
    ///
    /// [`StorageError::ConversationAlreadyOpen`] si une conversation est déjà ouverte.
    pub fn open_conversation(
        &mut self,
        configuration: &Configuration,
        now: Timestamp,
    ) -> Result<ConversationId, StorageError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if current(&transaction)?.is_some() {
            return Err(StorageError::ConversationAlreadyOpen);
        }
        transaction.execute(
            "INSERT INTO conversations (opened_at_ms) VALUES (?1)",
            [to_millis(now)],
        )?;
        let id = transaction.last_insert_rowid();
        transaction.execute(
            "INSERT INTO configurations (conversation_id, starts_at_seq, created_at_ms, system, \
             tools) VALUES (?1, 0, ?2, ?3, ?4)",
            params![
                id,
                to_millis(now),
                configuration.system,
                configuration.tools
            ],
        )?;
        transaction.commit()?;
        Ok(ConversationId(id))
    }

    /// Conversation ouverte, s'il y en a une.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si SQLite échoue.
    pub fn current_conversation(&self) -> Result<Option<ConversationId>, StorageError> {
        current(&self.connection)
    }

    /// Archive une conversation ouverte : elle reste lisible mais ne reçoit plus de message.
    ///
    /// # Errors
    ///
    /// [`StorageError::ConversationNotOpen`] si elle est absente ou déjà archivée.
    pub fn archive_conversation(
        &mut self,
        id: ConversationId,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        let changed = self.connection.execute(
            "UPDATE conversations SET archived_at_ms = ?2 WHERE id = ?1 AND archived_at_ms IS NULL",
            params![id.0, to_millis(now)],
        )?;
        if changed == 0 {
            return Err(StorageError::ConversationNotOpen);
        }
        Ok(())
    }
}

fn current(connection: &rusqlite::Connection) -> Result<Option<ConversationId>, StorageError> {
    let id = connection
        .query_row(
            "SELECT id FROM conversations WHERE archived_at_ms IS NULL",
            [],
            |row| row.get(0),
        )
        .optional()?;
    Ok(id.map(ConversationId))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_store::tests::{configuration, now, store_with_conversation};

    #[test]
    fn should_have_no_current_conversation_when_store_is_new() {
        // Arrange
        let store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        let current = store.current_conversation().expect("état lu");

        // Assert
        assert_eq!(current, None);
    }

    #[test]
    fn should_return_opened_conversation_as_current_when_one_is_open() {
        // Arrange
        let (store, conversation) = store_with_conversation();

        // Act
        let current = store.current_conversation().expect("état lu");

        // Assert
        assert_eq!(current, Some(conversation));
    }

    #[test]
    fn should_reject_opening_when_one_is_open() {
        // Arrange
        let (mut store, _conversation) = store_with_conversation();

        // Act
        let result = store.open_conversation(&configuration("v1"), now());

        // Assert
        assert!(matches!(result, Err(StorageError::ConversationAlreadyOpen)));
    }

    #[test]
    fn should_open_new_conversation_when_previous_archived() {
        // Arrange
        let (mut store, first) = store_with_conversation();
        store.archive_conversation(first, now()).expect("archivée");

        // Act
        let second = store.open_conversation(&configuration("v1"), now());

        // Assert
        assert!(second.is_ok_and(|second| second != first));
    }

    #[test]
    fn should_reject_archiving_when_already_archived() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        store
            .archive_conversation(conversation, now())
            .expect("archivée");

        // Act
        let result = store.archive_conversation(conversation, now());

        // Assert
        assert!(matches!(result, Err(StorageError::ConversationNotOpen)));
    }

    #[test]
    fn should_refuse_unarchiving_when_updated_directly() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        store
            .archive_conversation(conversation, now())
            .expect("archivée");

        // Act
        let result = store
            .connection
            .execute("UPDATE conversations SET archived_at_ms = NULL", []);

        // Assert
        assert!(result.is_err());
    }

    #[test]
    fn should_refuse_deleting_conversation_when_deleted_directly() {
        // Arrange
        let (store, _conversation) = store_with_conversation();

        // Act
        let result = store.connection.execute("DELETE FROM conversations", []);

        // Assert
        assert!(result.is_err());
    }
}
