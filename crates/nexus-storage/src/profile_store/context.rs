//! Contexte à envoyer à l'API (ADR-0011) : la configuration en vigueur, le dernier bloc de
//! compaction, puis les messages qu'il conserve et ceux qui le suivent.

use std::fmt;

use jiff::Timestamp;
use rusqlite::{OptionalExtension, Row};

use super::{Configuration, ConversationId, MessageKind, ProfileStore, Role, Seq};
use crate::convert::from_millis;
use crate::error::StorageError;

const CONTEXT_QUERY: &str = "
    WITH last AS (
        SELECT seq, first_kept_seq FROM messages
        WHERE conversation_id = ?1 AND kind = 'compaction'
        ORDER BY seq DESC LIMIT 1
    )
    SELECT m.seq, m.kind, m.role, m.created_at_ms, m.body FROM messages m
    WHERE m.conversation_id = ?1
      AND (m.seq = (SELECT seq FROM last)
           OR (m.kind = 'message' AND m.seq >= coalesce((SELECT first_kept_seq FROM last), 0)))
    ORDER BY m.kind = 'message', m.seq";

/// Entrée de l'historique relue.
#[derive(Clone, PartialEq, Eq)]
pub struct StoredMessage {
    pub seq: Seq,
    pub kind: MessageKind,
    pub role: Role,
    pub created_at: Timestamp,
    pub body: String,
}

impl fmt::Debug for StoredMessage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StoredMessage")
            .field("seq", &self.seq)
            .field("kind", &self.kind)
            .field("role", &self.role)
            .finish_non_exhaustive()
    }
}

/// Ce qu'une requête envoie : configuration figée et messages, dans l'ordre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestContext {
    pub configuration: Configuration,
    pub messages: Vec<StoredMessage>,
}

impl ProfileStore {
    /// Construit le contexte de la prochaine requête d'une conversation.
    ///
    /// # Errors
    ///
    /// [`StorageError::ConversationNotOpen`] si la conversation n'existe pas.
    pub fn request_context(
        &self,
        conversation: ConversationId,
    ) -> Result<RequestContext, StorageError> {
        let configuration = self
            .connection
            .query_row(
                "SELECT system, tools FROM configurations WHERE conversation_id = ?1 \
                 ORDER BY starts_at_seq DESC LIMIT 1",
                [conversation.0],
                |row| {
                    Ok(Configuration {
                        system: row.get(0)?,
                        tools: row.get(1)?,
                    })
                },
            )
            .optional()?
            .ok_or(StorageError::ConversationNotOpen)?;
        let mut statement = self.connection.prepare(CONTEXT_QUERY)?;
        let messages = statement
            .query_map([conversation.0], read_raw)?
            .map(|raw| raw?.into_message())
            .collect::<Result<_, _>>()?;
        Ok(RequestContext {
            configuration,
            messages,
        })
    }
}

/// Ligne brute, avant validation des codes et de l'instant.
struct RawMessage {
    seq: i64,
    kind: String,
    role: String,
    created_at_ms: i64,
    body: String,
}

fn read_raw(row: &Row<'_>) -> rusqlite::Result<RawMessage> {
    Ok(RawMessage {
        seq: row.get(0)?,
        kind: row.get(1)?,
        role: row.get(2)?,
        created_at_ms: row.get(3)?,
        body: row.get(4)?,
    })
}

impl RawMessage {
    fn into_message(self) -> Result<StoredMessage, StorageError> {
        Ok(StoredMessage {
            seq: Seq(self.seq),
            kind: MessageKind::from_stored(&self.kind)?,
            role: Role::from_stored(&self.role)?,
            created_at: from_millis(self.created_at_ms)?,
            body: self.body,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_store::tests::{
        compaction, configuration, message, now, store_with_conversation,
    };

    fn say(store: &mut ProfileStore, conversation: ConversationId) -> Seq {
        store
            .append_message(conversation, &message(Role::User, "bonjour"), now())
            .expect("message ajouté")
    }

    fn compact(store: &mut ProfileStore, conversation: ConversationId, kept: Option<Seq>) {
        store
            .append_compaction(conversation, &compaction(kept), now())
            .expect("compaction ajoutée");
    }

    fn seqs(store: &ProfileStore, conversation: ConversationId) -> Vec<i64> {
        store
            .request_context(conversation)
            .expect("contexte lu")
            .messages
            .iter()
            .map(|message| message.seq.0)
            .collect()
    }

    #[test]
    fn should_return_all_messages_when_no_compaction() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        say(&mut store, conversation);
        say(&mut store, conversation);

        // Act
        let context = seqs(&store, conversation);

        // Assert
        assert_eq!(context, [0, 1]);
    }

    #[test]
    fn should_start_with_latest_compaction_when_compacted() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        let kept = say(&mut store, conversation);
        compact(&mut store, conversation, Some(kept));

        // Act
        let context = store.request_context(conversation).expect("contexte lu");

        // Assert
        assert_eq!(context.messages[0].kind, MessageKind::Compaction);
    }

    #[test]
    fn should_include_kept_messages_when_partial_compaction() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        say(&mut store, conversation);
        let kept = say(&mut store, conversation);
        compact(&mut store, conversation, Some(kept));

        // Act
        let context = seqs(&store, conversation);

        // Assert
        assert_eq!(context, [2, 1]);
    }

    #[test]
    fn should_ignore_older_compactions_when_compacted_twice() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        say(&mut store, conversation);
        let first_kept = say(&mut store, conversation);
        compact(&mut store, conversation, Some(first_kept));
        let second_kept = say(&mut store, conversation);
        compact(&mut store, conversation, Some(second_kept));
        say(&mut store, conversation);

        // Act
        let context = seqs(&store, conversation);

        // Assert
        assert_eq!(context, [4, 3, 5]);
    }

    #[test]
    fn should_return_only_following_messages_when_full_compaction() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        say(&mut store, conversation);
        compact(&mut store, conversation, None);
        say(&mut store, conversation);

        // Act
        let context = seqs(&store, conversation);

        // Assert
        assert_eq!(context, [1, 2]);
    }

    #[test]
    fn should_return_latest_configuration_when_changed() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        compact(&mut store, conversation, None);
        store
            .change_configuration(conversation, &configuration("v2"), now())
            .expect("configuration changée");

        // Act
        let context = store.request_context(conversation).expect("contexte lu");

        // Assert
        assert_eq!(context.configuration, configuration("v2"));
    }

    #[test]
    fn should_extend_previous_context_as_prefix_when_message_appended() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        say(&mut store, conversation);
        let before = store.request_context(conversation).expect("contexte lu");
        say(&mut store, conversation);

        // Act
        let after = store.request_context(conversation).expect("contexte lu");

        // Assert
        assert!(after.messages.starts_with(&before.messages));
    }

    #[test]
    fn should_return_not_open_when_conversation_missing() {
        // Arrange
        let (store, _conversation) = store_with_conversation();

        // Act
        let result = store.request_context(ConversationId(999));

        // Assert
        assert!(matches!(result, Err(StorageError::ConversationNotOpen)));
    }

    #[test]
    fn should_keep_context_readable_when_conversation_archived() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        say(&mut store, conversation);
        store
            .archive_conversation(conversation, now())
            .expect("archivée");

        // Act
        let context = seqs(&store, conversation);

        // Assert
        assert_eq!(context, [0]);
    }

    #[test]
    fn should_reload_system_role_when_context_requested() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        store
            .append_message(conversation, &message(Role::System, "date"), now())
            .expect("message système ajouté");

        // Act
        let context = store.request_context(conversation).expect("contexte lu");

        // Assert
        assert_eq!(context.messages[0].role, Role::System);
    }
}
