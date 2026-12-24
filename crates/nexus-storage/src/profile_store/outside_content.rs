//! Conversations qui contiennent un texte écrit par n'importe qui (ADR-0018, D6).

use jiff::Timestamp;
use rusqlite::params;

use super::{ConversationId, ProfileStore};
use crate::convert::to_millis;
use crate::error::StorageError;

/// Origine d'un contenu extérieur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutsideSource {
    File,
    Web,
    Screen,
}

/// Contenus extérieurs qu'une conversation a reçus.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OutsideContent {
    pub file: bool,
    pub web: bool,
    pub screen: bool,
}

impl OutsideContent {
    #[must_use]
    pub const fn is_any(self) -> bool {
        self.file || self.web || self.screen
    }

    /// Réunit les deux.
    #[must_use]
    pub const fn or(self, other: Self) -> Self {
        Self {
            file: self.file || other.file,
            web: self.web || other.web,
            screen: self.screen || other.screen,
        }
    }
}

impl From<OutsideSource> for OutsideContent {
    fn from(source: OutsideSource) -> Self {
        Self {
            file: source == OutsideSource::File,
            web: source == OutsideSource::Web,
            screen: source == OutsideSource::Screen,
        }
    }
}

impl ProfileStore {
    /// Marque `conversation` pour de bon avec `content` ; sans effet pour ce qui l'est déjà.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si la conversation n'existe pas ou si SQLite échoue.
    pub fn mark_outside_content(
        &mut self,
        conversation: ConversationId,
        content: OutsideContent,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        let sources = [
            (content.file, "file"),
            (content.web, "web"),
            (content.screen, "screen"),
        ];
        for (is_read, source) in sources {
            if is_read {
                self.connection.execute(
                    "INSERT INTO outside_content (conversation_id, source, since_ms) \
                     VALUES (?1, ?2, ?3) ON CONFLICT (conversation_id, source) DO NOTHING",
                    params![conversation.0, source, to_millis(now)],
                )?;
            }
        }
        Ok(())
    }

    /// Contenus extérieurs reçus par `conversation`.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si SQLite échoue.
    pub fn outside_content(
        &self,
        conversation: ConversationId,
    ) -> Result<OutsideContent, StorageError> {
        let content = self.connection.query_row(
            "SELECT coalesce(max(source = 'file'), 0), coalesce(max(source = 'web'), 0), \
             coalesce(max(source = 'screen'), 0) \
             FROM outside_content WHERE conversation_id = ?1",
            [conversation.0],
            |row| {
                Ok(OutsideContent {
                    file: row.get(0)?,
                    web: row.get(1)?,
                    screen: row.get(2)?,
                })
            },
        )?;
        Ok(content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_store::MIGRATIONS;
    use crate::profile_store::tests::{configuration, now, store_with_conversation};

    const WEB: OutsideContent = OutsideContent {
        file: false,
        web: true,
        screen: false,
    };

    #[test]
    fn should_stay_marked_when_marked_twice() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        let before = store.outside_content(conversation).expect("marque lue");

        // Act
        for _ in 0..2 {
            store
                .mark_outside_content(conversation, WEB, now())
                .expect("conversation marquée");
        }

        // Assert
        let after = store.outside_content(conversation).expect("marque lue");
        assert_eq!((before, after), (OutsideContent::default(), WEB));
    }

    #[test]
    fn should_keep_mark_and_accept_screen_when_version_ten_base_migrated() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        let path = dir.path().join("profil.sqlite");
        let old = crate::connection::open_file(&path, &MIGRATIONS[..10]).expect("base v10");
        let mut store = ProfileStore {
            connection: old,
            owner: None,
        };
        store
            .connection
            .execute("INSERT INTO conversations (opened_at_ms) VALUES (0)", [])
            .expect("conversation ouverte");
        let conversation = ConversationId(store.connection.last_insert_rowid());
        store
            .mark_outside_content(conversation, WEB, now())
            .expect("conversation marquée");
        drop(store);

        // Act
        let connection = crate::connection::open_file(&path, MIGRATIONS).expect("base migrée");
        let mut store = ProfileStore {
            connection,
            owner: None,
        };
        store
            .mark_outside_content(conversation, OutsideSource::Screen.into(), now())
            .expect("écran accepté");

        // Assert
        let content = store.outside_content(conversation).expect("marque lue");
        assert_eq!(content, WEB.or(OutsideSource::Screen.into()));
    }

    #[test]
    fn should_not_be_marked_when_conversation_is_new() {
        // Arrange
        let (mut store, marked) = store_with_conversation();
        store
            .mark_outside_content(marked, WEB, now())
            .expect("conversation marquée");
        store
            .archive_conversation(marked, now())
            .expect("conversation archivée");

        // Act
        let fresh = store
            .open_conversation(&configuration("v1"), now())
            .expect("conversation ouverte");

        // Assert
        let content = store.outside_content(fresh).expect("marque lue");
        assert_eq!(content, OutsideContent::default());
    }

    #[test]
    fn should_refuse_removal_when_conversation_is_marked() {
        // Arrange
        let (mut store, conversation) = store_with_conversation();
        store
            .mark_outside_content(conversation, WEB, now())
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
            .query_row(
                "SELECT count(*) FROM outside_content WHERE source = 'file'",
                [],
                |row| row.get(0),
            )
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
