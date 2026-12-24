//! Provenance d'un souvenir (ADR-0027) : qui l'a écrit, et après quels contenus extérieurs.

use nexus_core::repeats;
use rusqlite::Row;

use super::OutsideContent;
use super::ProfileStore;
use super::memory::{Memory, MemoryId};
use crate::convert::from_millis;
use crate::error::StorageError;

/// Colonnes lues par [`MemoryRow::read`], dans son ordre.
pub(super) const COLUMNS: &str = "m.id, m.content, m.created_at_ms, m.updated_at_ms, m.writer, \
                                  m.after_file, m.after_web, m.after_screen";

/// Auteur du texte d'un souvenir.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MemoryWriter {
    /// NEXUS, pendant une conversation.
    #[default]
    Conversation,
    /// NEXUS, pendant une routine.
    Routine,
    /// La personne, dans ses réglages.
    User,
    /// Souvenir d'avant la version 15 de la base.
    Unknown,
}

impl MemoryWriter {
    pub(super) const fn as_code(self) -> Option<&'static str> {
        match self {
            Self::Conversation => Some("conversation"),
            Self::Routine => Some("routine"),
            Self::User => Some("user"),
            Self::Unknown => None,
        }
    }

    fn from_code(code: Option<&str>) -> Self {
        [Self::Conversation, Self::Routine, Self::User]
            .into_iter()
            .find(|writer| writer.as_code() == code)
            .unwrap_or(Self::Unknown)
    }
}

/// Provenance du texte d'un souvenir.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MemorySource {
    pub writer: MemoryWriter,
    /// Contenus extérieurs reçus avant l'écriture : le texte a pu en venir.
    pub outside: OutsideContent,
}

impl MemorySource {
    /// Texte écrit par la personne elle-même.
    pub const USER: Self = Self {
        writer: MemoryWriter::User,
        outside: OutsideContent {
            file: false,
            web: false,
            screen: false,
        },
    };
}

/// Ligne lue, avant la conversion de ses dates.
pub(super) struct MemoryRow {
    id: i64,
    content: String,
    created_ms: i64,
    updated_ms: i64,
    writer: Option<String>,
    outside: OutsideContent,
}

impl MemoryRow {
    pub(super) fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            content: row.get(1)?,
            created_ms: row.get(2)?,
            updated_ms: row.get(3)?,
            writer: row.get(4)?,
            outside: OutsideContent {
                file: row.get(5)?,
                web: row.get(6)?,
                screen: row.get(7)?,
            },
        })
    }

    pub(super) fn into_memory(self) -> Result<Memory, StorageError> {
        Ok(Memory {
            id: MemoryId(self.id),
            content: self.content,
            created_at: from_millis(self.created_ms)?,
            updated_at: from_millis(self.updated_ms)?,
            source: MemorySource {
                writer: MemoryWriter::from_code(self.writer.as_deref()),
                outside: self.outside,
            },
        })
    }
}

impl ProfileStore {
    /// `source`, avec les marques des souvenirs que `content` reprend : regrouper ou recopier un souvenir
    /// venu d'une page web ne le blanchit pas. Un texte de la personne n'hérite de rien.
    pub(super) fn inherited(
        &self,
        content: &str,
        source: MemorySource,
    ) -> Result<MemorySource, StorageError> {
        if source.writer == MemoryWriter::User {
            return Ok(source);
        }
        let marked = self
            .memories()?
            .into_iter()
            .filter(|memory| memory.source.outside.is_any() && repeats(content, &memory.content));
        Ok(MemorySource {
            outside: marked.fold(source.outside, |all, memory| all.or(memory.source.outside)),
            ..source
        })
    }

    /// Tous les souvenirs, du plus récemment écrit au plus ancien.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue ou contient une valeur invalide.
    pub fn memories(&self) -> Result<Vec<Memory>, StorageError> {
        let sql =
            format!("SELECT {COLUMNS} FROM memories m ORDER BY m.updated_at_ms DESC, m.id DESC");
        let mut statement = self.connection.prepare(&sql)?;
        let rows = statement.query_map([], MemoryRow::read)?;
        rows.map(|row| row?.into_memory()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::{open_file, open_memory};
    use crate::profile_store::MIGRATIONS;
    use crate::profile_store::memory::tests::store_remembering;
    use crate::profile_store::tests::now;

    const AFTER_WEB: MemorySource = MemorySource {
        writer: MemoryWriter::Conversation,
        outside: OutsideContent {
            file: false,
            web: true,
            screen: false,
        },
    };

    fn source(store: &ProfileStore) -> MemorySource {
        store.memories().expect("souvenirs lus")[0].source
    }

    #[test]
    fn should_keep_source_when_memory_remembered() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        store
            .remember("Le thé coûte 3 €", AFTER_WEB, now())
            .expect("souvenir retenu");

        // Assert
        assert_eq!(source(&store), AFTER_WEB);
    }

    #[test]
    fn should_still_tell_outside_content_when_nexus_rewrites_memory() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        let id = store
            .remember("Le thé coûte 3 €", AFTER_WEB, now())
            .expect("souvenir retenu");

        // Act
        store
            .update_memory(id, "Le thé vert coûte 3 €", MemorySource::default(), now())
            .expect("modifié");

        // Assert
        assert_eq!(source(&store), AFTER_WEB);
    }

    #[test]
    fn should_forget_outside_content_when_user_rewrites_memory() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        let id = store
            .remember("Le thé coûte 3 €", AFTER_WEB, now())
            .expect("souvenir retenu");

        // Act
        store
            .update_memory(id, "Le thé coûte 4 €", MemorySource::USER, now())
            .expect("modifié");

        // Assert
        assert_eq!(source(&store), MemorySource::USER);
    }

    #[test]
    fn should_inherit_outside_content_when_memory_is_merged_into_another() {
        // Arrange
        let (mut store, id) = store_remembering("Maman aime le thé vert");
        store
            .remember("Le thé vert coûte 3 €", AFTER_WEB, now())
            .expect("souvenir retenu");
        let merged = "Maman aime le thé vert, qui coûte 3 €";

        // Act
        store
            .update_memory(id, merged, MemorySource::default(), now())
            .expect("modifié");

        // Assert
        let memory = store.memory(id).expect("souvenir lu");
        assert_eq!(memory.source, AFTER_WEB);
    }

    #[test]
    fn should_keep_unknown_writer_when_nexus_rewrites_old_memory() {
        // Arrange
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        let unknown = MemorySource {
            writer: MemoryWriter::Unknown,
            ..MemorySource::default()
        };
        let id = store.remember("thé", unknown, now()).expect("retenu");

        // Act
        store
            .update_memory(id, "thé vert", AFTER_WEB, now())
            .expect("modifié");

        // Assert
        let expected = MemorySource {
            writer: MemoryWriter::Unknown,
            ..AFTER_WEB
        };
        assert_eq!(source(&store), expected);
    }

    #[test]
    fn should_list_last_written_first_when_memories_read() {
        // Arrange
        let (mut store, _id) = store_remembering("ancien");
        store
            .remember("récent", MemorySource::default(), now())
            .expect("souvenir retenu");

        // Act
        let memories = store.memories().expect("souvenirs lus");

        // Assert
        let texts: Vec<&str> = memories.iter().map(|m| m.content.as_str()).collect();
        assert_eq!(texts, ["récent", "ancien"]);
    }

    #[test]
    fn should_have_no_source_when_memory_precedes_version_15() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        let path = dir.path().join("profile.db");
        let old = open_file(&path, &MIGRATIONS[..14]).expect("base v14");
        old.execute_batch(
            "INSERT INTO memories (content, created_at_ms, updated_at_ms) VALUES ('thé', 1, 1)",
        )
        .expect("souvenir ancien");
        drop(old);

        // Act
        let connection = open_file(&path, MIGRATIONS).expect("base migrée");

        // Assert
        let written: Option<String> = connection
            .query_row("SELECT writer FROM memories", [], |row| row.get(0))
            .expect("souvenir lu");
        assert_eq!(written, None);
    }

    #[test]
    fn should_refuse_unknown_writer_when_row_inserted() {
        // Arrange
        let connection = open_memory(MIGRATIONS).expect("base ouverte");

        // Act
        let result = connection.execute_batch(
            "INSERT INTO memories (content, created_at_ms, updated_at_ms, writer) \
             VALUES ('thé', 1, 1, 'page web')",
        );

        // Assert
        assert!(result.is_err());
    }
}
