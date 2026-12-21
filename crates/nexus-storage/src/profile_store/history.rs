//! Historique montré à l'utilisateur : le texte de la conversation ouverte, sans le JSON envoyé
//! à l'API.
//!
//! Seul le texte cherchable est relu (ADR-0004) : il ne garde que les blocs de texte. Les appels
//! et résultats d'outil, les messages de date et les résumés de compaction n'y figurent pas.

use std::fmt;

use jiff::Timestamp;
use rusqlite::params;

use super::{ConversationId, ProfileStore, Role, Seq};
use crate::convert::from_millis;
use crate::error::StorageError;

/// Message tel que l'interface l'affiche.
#[derive(Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub seq: Seq,
    pub role: Role,
    pub created_at: Timestamp,
    pub text: String,
    /// Le texte a été coupé à la longueur demandée.
    pub truncated: bool,
}

impl fmt::Debug for HistoryEntry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HistoryEntry")
            .field("seq", &self.seq)
            .field("role", &self.role)
            .finish_non_exhaustive()
    }
}

impl ProfileStore {
    /// Les `limit` derniers messages lisibles de `conversation`, du plus ancien au plus récent,
    /// chacun coupé à `max_chars` caractères.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si la lecture échoue, [`StorageError::CorruptValue`] sur une
    /// valeur enregistrée illisible.
    pub fn conversation_history(
        &self,
        conversation: ConversationId,
        limit: usize,
        max_chars: usize,
    ) -> Result<Vec<HistoryEntry>, StorageError> {
        // Des bornes : au-delà de i64, elles ne limitent de toute façon plus rien.
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let max_chars = i64::try_from(max_chars).unwrap_or(i64::MAX);
        // Coupé par SQLite (en caractères) : un très long message n'est jamais lu en entier.
        let mut statement = self.connection.prepare(
            "SELECT seq, role, created_at_ms, substr(search_text, 1, ?3), \
             length(search_text) > ?3 FROM messages \
             WHERE conversation_id = ?1 AND kind = 'message' AND role IN ('user', 'assistant') \
             AND search_text <> '' ORDER BY seq DESC LIMIT ?2",
        )?;
        let rows = statement.query_map(params![conversation.0, limit, max_chars], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, bool>(4)?,
            ))
        })?;
        let mut entries = Vec::new();
        for row in rows {
            let (seq, role, created_at, text, truncated) = row?;
            entries.push(HistoryEntry {
                seq: Seq(seq),
                role: Role::from_stored(&role)?,
                created_at: from_millis(created_at)?,
                text,
                truncated,
            });
        }
        entries.reverse();
        Ok(entries)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{compaction, message, now, store_with_conversation};
    use super::*;
    use crate::NewMessage;

    fn texts(entries: &[HistoryEntry]) -> Vec<(Role, &str)> {
        entries
            .iter()
            .map(|entry| (entry.role, entry.text.as_str()))
            .collect()
    }

    #[test]
    fn should_return_messages_in_order_when_conversation_read() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        for (role, text) in [(Role::User, "Bonjour"), (Role::Assistant, "Salut !")] {
            store
                .append_message(conversation, &message(role, text), now())
                .expect("message ajouté");
        }

        // Act
        let entries = store
            .conversation_history(conversation, 200, 1_000)
            .expect("historique lu");

        // Assert
        assert_eq!(
            texts(&entries),
            [(Role::User, "Bonjour"), (Role::Assistant, "Salut !")]
        );
    }

    #[test]
    fn should_skip_date_tool_and_compaction_entries_when_conversation_read() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        let tool_result = NewMessage {
            role: Role::User,
            body: "{}".to_owned(),
            search_text: String::new(),
        };
        let date = message(Role::System, "Nous sommes lundi.");
        for entry in [&message(Role::User, "Retiens ça"), &tool_result, &date] {
            store
                .append_message(conversation, entry, now())
                .expect("message ajouté");
        }
        store
            .append_compaction(conversation, &compaction(None), now())
            .expect("compaction ajoutée");

        // Act
        let entries = store
            .conversation_history(conversation, 200, 1_000)
            .expect("historique lu");

        // Assert
        assert_eq!(texts(&entries), [(Role::User, "Retiens ça")]);
    }

    #[test]
    fn should_keep_only_the_latest_entries_when_limit_reached() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        for text in ["un", "deux", "trois"] {
            store
                .append_message(conversation, &message(Role::User, text), now())
                .expect("message ajouté");
        }

        // Act
        let entries = store
            .conversation_history(conversation, 2, 1_000)
            .expect("historique lu");

        // Assert
        assert_eq!(
            texts(&entries),
            [(Role::User, "deux"), (Role::User, "trois")]
        );
    }

    #[test]
    fn should_cut_long_text_when_longer_than_max_chars() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        for text in ["éléphant", "chat"] {
            store
                .append_message(conversation, &message(Role::User, text), now())
                .expect("message ajouté");
        }

        // Act
        let entries = store
            .conversation_history(conversation, 200, 4)
            .expect("historique lu");

        // Assert
        let cut: Vec<_> = entries
            .iter()
            .map(|entry| (entry.text.as_str(), entry.truncated))
            .collect();
        assert_eq!(cut, [("élép", true), ("chat", false)]);
    }

    #[test]
    fn should_hide_text_when_entry_formatted_for_debug() {
        // Arrange
        let entry = HistoryEntry {
            seq: Seq(0),
            role: Role::User,
            created_at: now(),
            text: "secret".to_owned(),
            truncated: false,
        };

        // Act
        let shown = format!("{entry:?}");

        // Assert
        assert!(!shown.contains("secret"));
    }
}
