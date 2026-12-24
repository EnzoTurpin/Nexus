//! Historique en ajout seul (ADR-0004) : messages et blocs de compaction (ADR-0011).
//!
//! Les règles qui portent sur plusieurs lignes sont vérifiées ici, dans une transaction
//! `IMMEDIATE` ; les triggers du schéma ne sont qu'un filet contre toute modification.

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use super::{ConversationId, NewCompaction, NewMessage, ProfileStore, Role, Seq};
use crate::convert::to_millis;
use crate::error::StorageError;

impl ProfileStore {
    /// Ajoute un message à la suite de la conversation ouverte.
    ///
    /// # Errors
    ///
    /// [`StorageError::ConversationNotOpen`] si la conversation est absente ou archivée.
    pub fn append_message(
        &mut self,
        conversation: ConversationId,
        message: &NewMessage,
        now: Timestamp,
    ) -> Result<Seq, StorageError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        ensure_open(&transaction, conversation)?;
        let seq = insert_message(&transaction, conversation, message, now)?;
        transaction.commit()?;
        Ok(Seq(seq))
    }

    /// Ajoute `messages` à la suite de la conversation ouverte : tous, ou aucun.
    ///
    /// # Errors
    ///
    /// [`StorageError::ConversationNotOpen`] si la conversation est absente ou archivée.
    pub fn append_messages(
        &mut self,
        conversation: ConversationId,
        messages: &[NewMessage],
        now: Timestamp,
    ) -> Result<(), StorageError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        ensure_open(&transaction, conversation)?;
        for message in messages {
            insert_message(&transaction, conversation, message, now)?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Ajoute un bloc de compaction à la suite de la conversation ouverte.
    ///
    /// # Errors
    ///
    /// [`StorageError::InvalidCompaction`] si le premier message conservé n'existe pas encore,
    /// ou précède celui de la compaction précédente : le contexte réinjecterait des messages
    /// déjà résumés.
    pub fn append_compaction(
        &mut self,
        conversation: ConversationId,
        compaction: &NewCompaction,
        now: Timestamp,
    ) -> Result<Seq, StorageError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        ensure_open(&transaction, conversation)?;
        let seq = insert_compaction(&transaction, conversation, compaction, now)?;
        transaction.commit()?;
        Ok(Seq(seq))
    }
}

fn insert_message(
    connection: &Connection,
    conversation: ConversationId,
    message: &NewMessage,
    now: Timestamp,
) -> Result<i64, StorageError> {
    let seq = next_seq(connection, conversation)?;
    connection.execute(
        "INSERT INTO messages (conversation_id, seq, kind, role, created_at_ms, body, \
         search_text) VALUES (?1, ?2, 'message', ?3, ?4, ?5, ?6)",
        params![
            conversation.0,
            seq,
            message.role.as_str(),
            to_millis(now),
            message.body,
            message.search_text,
        ],
    )?;
    Ok(seq)
}

/// Insère un bloc de compaction dans une transaction déjà ouverte et renvoie son rang.
pub(super) fn insert_compaction(
    connection: &Connection,
    conversation: ConversationId,
    compaction: &NewCompaction,
    now: Timestamp,
) -> Result<i64, StorageError> {
    let seq = next_seq(connection, conversation)?;
    let first_kept = compaction.first_kept.map_or(seq, |kept| kept.0);
    let previous = last_compaction(connection, conversation)?.map_or(0, |last| last.first_kept);
    if first_kept > seq || first_kept < previous {
        return Err(StorageError::InvalidCompaction);
    }
    connection.execute(
        "INSERT INTO messages (conversation_id, seq, kind, role, created_at_ms, body, \
         search_text, first_kept_seq) VALUES (?1, ?2, 'compaction', ?3, ?4, ?5, ?6, ?7)",
        params![
            conversation.0,
            seq,
            Role::Assistant.as_str(),
            to_millis(now),
            compaction.body,
            compaction.search_text,
            first_kept,
        ],
    )?;
    Ok(seq)
}

/// Refuse une conversation absente ou archivée.
pub(super) fn ensure_open(
    connection: &Connection,
    conversation: ConversationId,
) -> Result<(), StorageError> {
    connection
        .query_row(
            "SELECT 1 FROM conversations WHERE id = ?1 AND archived_at_ms IS NULL",
            [conversation.0],
            |_| Ok(()),
        )
        .optional()?
        .ok_or(StorageError::ConversationNotOpen)
}

/// Rang que prendra la prochaine entrée de la conversation.
pub(super) fn next_seq(
    connection: &Connection,
    conversation: ConversationId,
) -> Result<i64, StorageError> {
    let next = connection.query_row(
        "SELECT coalesce(max(seq), -1) + 1 FROM messages WHERE conversation_id = ?1",
        [conversation.0],
        |row| row.get(0),
    )?;
    Ok(next)
}

/// Rang d'une compaction et celui du premier message qu'elle conserve.
pub(super) struct LastCompaction {
    pub(super) seq: i64,
    pub(super) first_kept: i64,
}

/// Dernière compaction de la conversation.
pub(super) fn last_compaction(
    connection: &Connection,
    conversation: ConversationId,
) -> Result<Option<LastCompaction>, StorageError> {
    let last = connection
        .query_row(
            "SELECT seq, first_kept_seq FROM messages WHERE conversation_id = ?1 \
             AND kind = 'compaction' ORDER BY seq DESC LIMIT 1",
            [conversation.0],
            |row| {
                Ok(LastCompaction {
                    seq: row.get(0)?,
                    first_kept: row.get(1)?,
                })
            },
        )
        .optional()?;
    Ok(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_store::tests::{compaction, message, now, store_with_conversation};

    fn append(store: &mut ProfileStore, conversation: ConversationId, text: &str) -> Seq {
        store
            .append_message(conversation, &message(Role::User, text), now())
            .expect("message ajouté")
    }

    #[test]
    fn should_start_seq_at_zero_when_first_message() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();

        // Act
        let seq = append(&mut store, conversation, "bonjour");

        // Assert
        assert_eq!(seq, Seq(0));
    }

    #[test]
    fn should_increment_seq_when_appending() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        append(&mut store, conversation, "bonjour");

        // Act
        let seq = append(&mut store, conversation, "ça va ?");

        // Assert
        assert_eq!(seq, Seq(1));
    }

    #[test]
    fn should_reject_append_when_conversation_archived() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        store
            .archive_conversation(conversation, now())
            .expect("archivée");

        // Act
        let result = store.append_message(conversation, &message(Role::User, "hé"), now());

        // Assert
        assert!(matches!(result, Err(StorageError::ConversationNotOpen)));
    }

    #[test]
    fn should_reject_body_when_not_json() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        let mut not_json = message(Role::User, "hé");
        not_json.body = "pas du JSON".to_owned();

        // Act
        let result = store.append_message(conversation, &not_json, now());

        // Assert
        assert!(matches!(result, Err(StorageError::Sqlite(_))));
    }

    #[test]
    fn should_refuse_update_when_message_updated_directly() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        append(&mut store, conversation, "bonjour");

        // Act
        let result = store
            .connection
            .execute("UPDATE messages SET search_text = 'autre'", []);

        // Assert
        assert!(result.is_err());
    }

    #[test]
    fn should_refuse_delete_when_message_deleted_directly() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        append(&mut store, conversation, "bonjour");

        // Act
        let result = store.connection.execute("DELETE FROM messages", []);

        // Assert
        assert!(result.is_err());
    }

    #[test]
    fn should_reject_compaction_when_first_kept_after_next_seq() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        append(&mut store, conversation, "bonjour");

        // Act
        let result = store.append_compaction(conversation, &compaction(Some(Seq(5))), now());

        // Assert
        assert!(matches!(result, Err(StorageError::InvalidCompaction)));
    }

    #[test]
    fn should_reject_compaction_when_first_kept_before_previous_compaction() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        append(&mut store, conversation, "un");
        let kept = append(&mut store, conversation, "deux");
        store
            .append_compaction(conversation, &compaction(Some(kept)), now())
            .expect("compaction ajoutée");

        // Act
        let result = store.append_compaction(conversation, &compaction(Some(Seq(0))), now());

        // Assert
        assert!(matches!(result, Err(StorageError::InvalidCompaction)));
    }

    #[test]
    fn should_find_accented_message_when_searching_without_accent() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        append(&mut store, conversation, "Ajoute une tâche pour demain");

        // Act
        let found: i64 = store
            .connection
            .query_row(
                "SELECT count(*) FROM messages_fts WHERE messages_fts MATCH 'tache'",
                [],
                |row| row.get(0),
            )
            .expect("recherche faite");

        // Assert
        assert_eq!(found, 1);
    }

    #[test]
    fn should_refuse_replace_when_message_replaced_directly() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        append(&mut store, conversation, "bonjour");

        // Act
        let result = store.connection.execute(
            "INSERT OR REPLACE INTO messages (id, conversation_id, seq, kind, role, \
             created_at_ms, body, search_text) SELECT id, conversation_id, seq, kind, role, \
             created_at_ms, '{}', 'autre' FROM messages",
            [],
        );

        // Assert
        assert!(result.is_err());
    }

    #[test]
    fn should_keep_no_message_when_one_of_them_is_refused() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        let unreadable = NewMessage {
            role: Role::System,
            body: "pas du JSON".to_owned(),
            search_text: String::new(),
        };

        // Act
        let result = store.append_messages(
            conversation,
            &[message(Role::User, "Bonjour"), unreadable],
            now(),
        );

        // Assert
        assert!(result.is_err());
        let history = store
            .conversation_history(conversation, 10, 1_000)
            .expect("historique lu");
        assert!(history.is_empty());
    }

    #[test]
    fn should_keep_messages_in_order_when_added_together() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        let turn = ["Un", "Deux"].map(|text| message(Role::User, text));

        // Act
        store
            .append_messages(conversation, &turn, now())
            .expect("messages ajoutés");

        // Assert
        let history = store
            .conversation_history(conversation, 10, 1_000)
            .expect("historique lu");
        let texts: Vec<&str> = history.iter().map(|entry| entry.text.as_str()).collect();
        assert_eq!(texts, ["Un", "Deux"]);
    }
}
