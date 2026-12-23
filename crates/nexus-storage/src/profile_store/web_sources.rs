//! Adresses trouvées sur le web, par conversation (ADR-0019) : les seules que NEXUS ouvre.

use jiff::Timestamp;
use rusqlite::params;

use super::ProfileStore;
use crate::convert::to_millis;
use crate::error::StorageError;

impl ProfileStore {
    /// Garde `urls` dans la conversation ouverte ; une adresse déjà connue est ignorée.
    ///
    /// # Errors
    ///
    /// [`StorageError::ConversationNotOpen`] sans conversation ouverte, [`StorageError::Sqlite`]
    /// si une adresse est hors bornes ou si SQLite échoue.
    pub fn record_web_sources<'a>(
        &mut self,
        urls: impl IntoIterator<Item = &'a str>,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        let conversation = self
            .current_conversation()?
            .ok_or(StorageError::ConversationNotOpen)?;
        let mut statement = self.connection.prepare(
            "INSERT INTO web_sources (conversation_id, url, found_at_ms) VALUES (?1, ?2, ?3) \
             ON CONFLICT (conversation_id, url) DO NOTHING",
        )?;
        for url in urls {
            statement.execute(params![conversation.0, url, to_millis(now)])?;
        }
        Ok(())
    }

    /// Dit si une recherche de la conversation ouverte a trouvé exactement `url`.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si SQLite échoue.
    pub fn is_web_source(&self, url: &str) -> Result<bool, StorageError> {
        let is_known = self.connection.query_row(
            "SELECT EXISTS (SELECT 1 FROM web_sources JOIN conversations \
             ON conversations.id = web_sources.conversation_id \
             WHERE conversations.archived_at_ms IS NULL AND web_sources.url = ?1)",
            [url],
            |row| row.get(0),
        )?;
        Ok(is_known)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_store::tests::{configuration, now, store_with_conversation};

    const URL: &str = "https://example.com/a";

    #[test]
    fn should_know_only_recorded_address_when_recorded_twice() {
        // Arrange
        let (mut store, _conversation) = store_with_conversation();

        // Act
        for _ in 0..2 {
            store
                .record_web_sources([URL], now())
                .expect("adresse gardée");
        }

        // Assert
        let known = [URL, "https://example.com/a?d=1"]
            .map(|url| store.is_web_source(url).expect("adresse cherchée"));
        assert_eq!(known, [true, false]);
    }

    #[test]
    fn should_forget_address_when_conversation_is_new() {
        // Arrange
        let (mut store, old) = store_with_conversation();
        store
            .record_web_sources([URL], now())
            .expect("adresse gardée");
        store
            .archive_conversation(old, now())
            .expect("conversation archivée");

        // Act
        store
            .open_conversation(&configuration("v1"), now())
            .expect("conversation ouverte");

        // Assert
        assert!(!store.is_web_source(URL).expect("adresse cherchée"));
    }

    #[test]
    fn should_refuse_address_when_no_conversation_is_open() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        let recorded = store.record_web_sources([URL], now());

        // Assert
        assert!(matches!(recorded, Err(StorageError::ConversationNotOpen)));
    }
}
