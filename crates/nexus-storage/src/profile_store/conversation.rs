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
        let id = insert(&transaction, configuration, false, now)?;
        transaction.commit()?;
        Ok(id)
    }

    /// Ouvre la conversation d'une routine, à côté de celle du profil. Celle qu'un arrêt brutal a
    /// laissée ouverte est archivée.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si SQLite échoue.
    pub fn open_routine_conversation(
        &mut self,
        configuration: &Configuration,
        now: Timestamp,
    ) -> Result<ConversationId, StorageError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute(
            "UPDATE conversations SET archived_at_ms = ?1 \
             WHERE routine = 1 AND archived_at_ms IS NULL",
            [to_millis(now)],
        )?;
        let id = insert(&transaction, configuration, true, now)?;
        transaction.commit()?;
        Ok(id)
    }

    /// Archive la conversation d'une routine, sans effet si un refus l'a déjà archivée.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si SQLite échoue.
    pub fn close_routine_conversation(
        &mut self,
        id: ConversationId,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        self.connection.execute(
            "UPDATE conversations SET archived_at_ms = ?2 \
             WHERE id = ?1 AND routine = 1 AND archived_at_ms IS NULL",
            params![id.0, to_millis(now)],
        )?;
        Ok(())
    }

    /// Textes des réponses de `conversation`, dans l'ordre, sans les vides.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si SQLite échoue.
    pub fn assistant_texts(
        &self,
        conversation: ConversationId,
    ) -> Result<Vec<String>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT search_text FROM messages WHERE conversation_id = ?1 AND kind = 'message' \
             AND role = 'assistant' AND trim(search_text) <> '' ORDER BY seq",
        )?;
        let rows = statement.query_map([conversation.0], |row| row.get(0))?;
        rows.collect::<Result<_, _>>().map_err(StorageError::from)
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

fn insert(
    connection: &rusqlite::Connection,
    configuration: &Configuration,
    is_routine: bool,
    now: Timestamp,
) -> Result<ConversationId, StorageError> {
    connection.execute(
        "INSERT INTO conversations (opened_at_ms, routine) VALUES (?1, ?2)",
        params![to_millis(now), is_routine],
    )?;
    let id = connection.last_insert_rowid();
    connection.execute(
        "INSERT INTO configurations (conversation_id, starts_at_seq, created_at_ms, system, \
         tools) VALUES (?1, 0, ?2, ?3, ?4)",
        params![
            id,
            to_millis(now),
            configuration.system,
            configuration.tools
        ],
    )?;
    Ok(ConversationId(id))
}

fn current(connection: &rusqlite::Connection) -> Result<Option<ConversationId>, StorageError> {
    let id = connection
        .query_row(
            "SELECT id FROM conversations WHERE archived_at_ms IS NULL AND routine = 0",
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
    fn should_keep_profile_conversation_current_when_routine_runs() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();

        // Act
        let routine = store.open_routine_conversation(&configuration("v1"), now());

        // Assert
        assert!(routine.is_ok_and(|routine| routine != conversation));
        assert_eq!(
            store.current_conversation().expect("lue"),
            Some(conversation)
        );
    }

    #[test]
    fn should_replace_routine_conversation_when_one_was_left_open() {
        // Arrange
        let (mut store, _conversation) = store_with_conversation();
        let left = store
            .open_routine_conversation(&configuration("v1"), now())
            .expect("ouverte");

        // Act
        let next = store.open_routine_conversation(&configuration("v1"), now());

        // Assert
        assert!(next.is_ok_and(|next| next != left));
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
