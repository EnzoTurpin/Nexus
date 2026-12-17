//! Changement de configuration (prompt système ou outils) en cours de conversation.
//!
//! L'ADR-0011 impose une compaction complète juste avant : la nouvelle configuration ne
//! s'applique qu'aux messages qui suivent le résumé.

use jiff::Timestamp;
use rusqlite::{OptionalExtension, TransactionBehavior, params};

use super::messages::{ensure_open, last_compaction, next_seq};
use super::{Configuration, ConversationId, ProfileStore};
use crate::convert::to_millis;
use crate::error::StorageError;

impl ProfileStore {
    /// Enregistre une nouvelle configuration, en vigueur à partir du prochain message.
    ///
    /// # Errors
    ///
    /// [`StorageError::ConfigurationRequiresFullCompaction`] si la dernière entrée n'est pas une
    /// compaction complète, ou si la configuration a déjà changé depuis.
    pub fn change_configuration(
        &mut self,
        conversation: ConversationId,
        configuration: &Configuration,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        ensure_open(&transaction, conversation)?;
        let next = next_seq(&transaction, conversation)?;
        let after_full_compaction = last_compaction(&transaction, conversation)?
            .is_some_and(|(seq, first_kept)| seq == first_kept && seq.checked_add(1) == Some(next));
        let already_changed = transaction
            .query_row(
                "SELECT 1 FROM configurations WHERE conversation_id = ?1 AND starts_at_seq = ?2",
                params![conversation.0, next],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if !after_full_compaction || already_changed {
            return Err(StorageError::ConfigurationRequiresFullCompaction);
        }
        transaction.execute(
            "INSERT INTO configurations (conversation_id, starts_at_seq, created_at_ms, system, \
             tools) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                conversation.0,
                next,
                to_millis(now),
                configuration.system,
                configuration.tools,
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_store::Role;
    use crate::profile_store::tests::{
        compaction, configuration, message, now, store_with_conversation,
    };

    #[test]
    fn should_reject_change_when_not_after_full_compaction() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        store
            .append_message(conversation, &message(Role::User, "bonjour"), now())
            .expect("message ajouté");

        // Act
        let result = store.change_configuration(conversation, &configuration("v2"), now());

        // Assert
        assert!(matches!(
            result,
            Err(StorageError::ConfigurationRequiresFullCompaction)
        ));
    }

    #[test]
    fn should_accept_change_when_after_full_compaction() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        store
            .append_compaction(conversation, &compaction(None), now())
            .expect("compaction ajoutée");

        // Act
        let result = store.change_configuration(conversation, &configuration("v2"), now());

        // Assert
        assert!(result.is_ok());
    }

    #[test]
    fn should_refuse_update_when_configuration_updated_directly() {
        // Arrange
        let (store, _conversation) = store_with_conversation();

        // Act
        let result = store
            .connection
            .execute("UPDATE configurations SET tools = '[1]'", []);

        // Assert
        assert!(result.is_err());
    }

    #[test]
    fn should_reject_second_change_when_no_new_compaction() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        store
            .append_compaction(conversation, &compaction(None), now())
            .expect("compaction ajoutée");
        store
            .change_configuration(conversation, &configuration("v2"), now())
            .expect("configuration changée");

        // Act
        let result = store.change_configuration(conversation, &configuration("v3"), now());

        // Assert
        assert!(matches!(
            result,
            Err(StorageError::ConfigurationRequiresFullCompaction)
        ));
    }

    #[test]
    fn should_reject_change_when_last_compaction_is_partial() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        let kept = store
            .append_message(conversation, &message(Role::User, "bonjour"), now())
            .expect("message ajouté");
        store
            .append_compaction(conversation, &compaction(Some(kept)), now())
            .expect("compaction ajoutée");

        // Act
        let result = store.change_configuration(conversation, &configuration("v2"), now());

        // Assert
        assert!(matches!(
            result,
            Err(StorageError::ConfigurationRequiresFullCompaction)
        ));
    }

    #[test]
    fn should_reject_change_when_conversation_archived() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        store
            .archive_conversation(conversation, now())
            .expect("archivée");

        // Act
        let result = store.change_configuration(conversation, &configuration("v2"), now());

        // Assert
        assert!(matches!(result, Err(StorageError::ConversationNotOpen)));
    }
}
