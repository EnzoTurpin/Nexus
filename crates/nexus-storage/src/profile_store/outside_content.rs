//! Conversations qui contiennent un texte écrit par n'importe qui (ADR-0018, D6).

use jiff::Timestamp;
use rusqlite::params;

use super::{ConversationId, ProfileStore};
use crate::convert::to_millis;
use crate::error::StorageError;

impl ProfileStore {
    /// Marque `conversation` pour de bon ; sans effet si elle l'est déjà.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si la conversation n'existe pas ou si SQLite échoue.
    pub fn mark_outside_content(
        &mut self,
        conversation: ConversationId,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        self.connection.execute(
            "INSERT INTO outside_content (conversation_id, since_ms) VALUES (?1, ?2) \
             ON CONFLICT (conversation_id) DO NOTHING",
            params![conversation.0, to_millis(now)],
        )?;
        Ok(())
    }

    /// Dit si `conversation` est marquée.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si SQLite échoue.
    pub fn has_outside_content(&self, conversation: ConversationId) -> Result<bool, StorageError> {
        let is_marked = self.connection.query_row(
            "SELECT EXISTS (SELECT 1 FROM outside_content WHERE conversation_id = ?1)",
            [conversation.0],
            |row| row.get(0),
        )?;
        Ok(is_marked)
    }
}

#[cfg(test)]
mod tests {
    use crate::profile_store::MIGRATIONS;
    use crate::profile_store::tests::{configuration, now, store_with_conversation};

    #[test]
    fn should_stay_marked_when_marked_twice() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        let before = store.has_outside_content(conversation).expect("marque lue");

        // Act
        for _ in 0..2 {
            store
                .mark_outside_content(conversation, now())
                .expect("conversation marquée");
        }

        // Assert
        let after = store.has_outside_content(conversation).expect("marque lue");
        assert_eq!((before, after), (false, true));
    }

    #[test]
    fn should_not_be_marked_when_conversation_is_new() {
        // Arrange
        let (mut store, marked) = store_with_conversation();
        store
            .mark_outside_content(marked, now())
            .expect("conversation marquée");
        store
            .archive_conversation(marked, now())
            .expect("conversation archivée");

        // Act
        let fresh = store
            .open_conversation(&configuration("v1"), now())
            .expect("conversation ouverte");

        // Assert
        assert!(!store.has_outside_content(fresh).expect("marque lue"));
    }

    #[test]
    fn should_refuse_removal_when_conversation_is_marked() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        store
            .mark_outside_content(conversation, now())
            .expect("conversation marquée");

        // Act
        let removed = store.connection.execute("DELETE FROM outside_content", []);

        // Assert
        assert!(removed.is_err());
    }

    /// Nombre de marques après la mise à jour d'une base v8, avec une conversation ouverte à
    /// l'instant 100 et une lecture de fichier consignée à l'instant 50, d'issue `outcome`.
    fn marks_after_migration(outcome: &str) -> i64 {
        let dir = tempfile::tempdir().expect("dossier temporaire");
        let path = dir.path().join("profil.sqlite");
        let old = crate::connection::open_file(&path, &MIGRATIONS[..8]).expect("base v8");
        old.execute("INSERT INTO conversations (opened_at_ms) VALUES (100)", [])
            .expect("conversation écrite");
        old.execute(
            "INSERT INTO audit_log (at_ms, tool, capability, risk, decision, outcome) \
             VALUES (50, 'read_file', 2, 'read', 'allow', ?1)",
            [outcome],
        )
        .expect("lecture consignée");
        drop(old);
        crate::connection::open_file(&path, MIGRATIONS)
            .expect("base migrée")
            .query_row("SELECT count(*) FROM outside_content", [], |row| row.get(0))
            .expect("marques comptées")
    }

    #[test]
    fn should_mark_open_conversation_when_clock_went_back_before_reading() {
        // Act
        let marks = marks_after_migration("succeeded");

        // Assert
        assert_eq!(marks, 1);
    }

    #[test]
    fn should_not_mark_open_conversation_when_no_reading_succeeded() {
        // Act
        let marks = marks_after_migration("failed");

        // Assert
        assert_eq!(marks, 0);
    }
}
