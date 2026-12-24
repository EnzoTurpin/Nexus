//! Base d'un profil (ADR-0006) : conversations, mémoire, notes, tâches, rappels, audit et
//! consommation.

mod allowed_folders;
mod audit;
mod audit_log;
mod audited;
mod chosen_apps;
mod configuration;
mod context;
mod conversation;
mod day;
mod history;
mod memory;
mod memory_guarded;
mod memory_search;
mod memory_source;
mod messages;
mod missed_reminders;
mod notes;
mod notes_search;
mod outside_content;
mod refused_sites;
mod reminders;
mod routines;
mod tasks;
mod tasks_list;
mod usage;
mod web_sources;

use std::fmt;
use std::path::Path;

use nexus_core::ProfileId;
use rusqlite::Connection;

pub use allowed_folders::AllowedFolder;
pub use audit::{ActionOutcome, AuditEntry, UserResponse};
pub use audit_log::AuditRecord;
pub use chosen_apps::{AppList, ChosenApp};
pub use context::{RequestContext, StoredMessage};
pub use history::HistoryEntry;
pub use memory::{Memory, MemoryId};
pub use memory_source::{MemorySource, MemoryWriter};
pub use notes::{Note, NoteId};
pub use outside_content::{OutsideContent, OutsideSource};
pub use reminders::{MAX_PENDING_REMINDERS, Reminder, ReminderDraft, ReminderId, ReminderState};
pub use routines::{Routine, RoutineDraft, RoutineId};
pub use tasks::{Task, TaskDraft, TaskId};
pub use tasks_list::TaskFilter;
pub use usage::UsageRecord;

use crate::backup::Backups;
use crate::connection;
use crate::error::StorageError;
use crate::paths::profile_path;
use crate::registry::UnlockedProfile;

pub(crate) const MIGRATIONS: &[&str] = &[
    include_str!("../schema/profile_v1.sql"),
    include_str!("../schema/profile_v2.sql"),
    include_str!("../schema/profile_v3.sql"),
    include_str!("../schema/profile_v4.sql"),
    include_str!("../schema/profile_v5.sql"),
    include_str!("../schema/profile_v6.sql"),
    include_str!("../schema/profile_v7.sql"),
    include_str!("../schema/profile_v8.sql"),
    include_str!("../schema/profile_v9.sql"),
    include_str!("../schema/profile_v10.sql"),
    include_str!("../schema/profile_v11.sql"),
    include_str!("../schema/profile_v12.sql"),
    include_str!("../schema/profile_v13.sql"),
    include_str!("../schema/profile_v14.sql"),
    include_str!("../schema/profile_v15.sql"),
];

/// Base SQLite d'un profil.
pub struct ProfileStore {
    connection: Connection,
    /// Profil de la base ; aucun pour une base en mémoire.
    owner: Option<ProfileId>,
}

impl ProfileStore {
    /// Refuse une preuve de PIN obtenue pour un autre profil.
    fn check_owner(&self, proof: &UnlockedProfile) -> Result<(), StorageError> {
        if self.owner.as_ref() == Some(proof.id()) {
            Ok(())
        } else {
            Err(StorageError::ProfileMismatch)
        }
    }

    /// Ouvre ou crée la base du profil déverrouillé, dans le dossier de données.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si le dossier ou la base est inaccessible, ou si son schéma est trop
    /// récent ; [`StorageError::DatabaseMissing`] si elle a disparu, ou a été
    /// vidée, alors qu'une sauvegarde existe.
    pub fn open(data_dir: &Path, unlocked: &UnlockedProfile) -> Result<Self, StorageError> {
        let path = profile_path(data_dir, unlocked.id());
        if connection::is_blank(&path)?
            && !Backups::local(data_dir).days_of(unlocked.id())?.is_empty()
        {
            return Err(StorageError::DatabaseMissing);
        }
        let connection = connection::open_file(&path, MIGRATIONS)?;
        Ok(Self {
            connection,
            owner: Some(unlocked.id().clone()),
        })
    }

    /// Ouvre une base de profil vide en mémoire.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si SQLite échoue.
    pub fn open_in_memory() -> Result<Self, StorageError> {
        let connection = connection::open_memory(MIGRATIONS)?;
        Ok(Self {
            connection,
            owner: None,
        })
    }
}

/// Identifiant d'une conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ConversationId(i64);

/// Rang d'un message dans sa conversation, à partir de 0.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Seq(i64);

impl Seq {
    /// Rang, à partir de 0.
    #[must_use]
    pub const fn get(self) -> i64 {
        self.0
    }
}

/// Auteur d'un message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
    /// Message système ajouté en cours de conversation, par exemple la date (ADR-0004).
    System,
}

impl Role {
    const fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Assistant => "assistant",
            Self::System => "system",
        }
    }

    fn from_stored(code: &str) -> Result<Self, StorageError> {
        match code {
            "user" => Ok(Self::User),
            "assistant" => Ok(Self::Assistant),
            "system" => Ok(Self::System),
            _ => Err(StorageError::CorruptValue),
        }
    }
}

/// Nature d'une entrée de l'historique.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    /// Message ordinaire.
    Message,
    /// Bloc de compaction (ADR-0011) : résumé des messages qui le précèdent.
    Compaction,
}

impl MessageKind {
    fn from_stored(code: &str) -> Result<Self, StorageError> {
        match code {
            "message" => Ok(Self::Message),
            "compaction" => Ok(Self::Compaction),
            _ => Err(StorageError::CorruptValue),
        }
    }
}

/// Prompt système et outils figés d'une conversation, en JSON.
#[derive(Clone, PartialEq, Eq)]
pub struct Configuration {
    pub system: String,
    pub tools: String,
}

impl fmt::Debug for Configuration {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Configuration")
            .finish_non_exhaustive()
    }
}

/// Message à ajouter : `body` est le JSON envoyé à l'API, `search_text` son texte cherchable.
#[derive(Clone)]
pub struct NewMessage {
    pub role: Role,
    pub body: String,
    pub search_text: String,
}

impl fmt::Debug for NewMessage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NewMessage")
            .field("role", &self.role)
            .finish_non_exhaustive()
    }
}

/// Bloc de compaction à ajouter.
///
/// `first_kept` désigne le premier message conservé après le résumé ; `None` pour une
/// compaction complète, qui ne conserve aucun message.
#[derive(Clone)]
pub struct NewCompaction {
    pub body: String,
    pub search_text: String,
    pub first_kept: Option<Seq>,
}

impl fmt::Debug for NewCompaction {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NewCompaction")
            .field("first_kept", &self.first_kept)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use jiff::Timestamp;

    use super::*;

    pub(crate) fn now() -> Timestamp {
        "2026-12-17T10:00:00Z".parse().expect("instant valide")
    }

    pub(crate) fn configuration(system: &str) -> Configuration {
        Configuration {
            system: format!("\"{system}\""),
            tools: "[]".to_owned(),
        }
    }

    pub(crate) fn message(role: Role, text: &str) -> NewMessage {
        NewMessage {
            role,
            body: format!("{{\"content\":\"{text}\"}}"),
            search_text: text.to_owned(),
        }
    }

    pub(crate) fn compaction(first_kept: Option<Seq>) -> NewCompaction {
        NewCompaction {
            body: "{\"type\":\"compaction\"}".to_owned(),
            search_text: "résumé".to_owned(),
            first_kept,
        }
    }

    pub(crate) fn store_with_conversation() -> (ProfileStore, ConversationId) {
        let mut store = ProfileStore::open_in_memory().expect("base ouverte");
        let conversation = store
            .open_conversation(&configuration("v1"), now())
            .expect("conversation ouverte");
        (store, conversation)
    }

    #[test]
    fn should_reach_latest_schema_version_when_opened() {
        // Arrange
        let store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        let version: i64 = store
            .connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("version lue");

        // Assert
        assert_eq!(version, 15);
    }

    #[test]
    fn should_keep_blocked_apps_when_version_eleven_base_migrated() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        let path = dir.path().join("profil.sqlite");
        let old = crate::connection::open_file(&path, &MIGRATIONS[..11]).expect("base v11");
        old.execute("INSERT INTO blocked_apps VALUES ('jeu', 'Jeu', 0)", [])
            .expect("application bloquée");
        drop(old);

        // Act
        let connection = crate::connection::open_file(&path, MIGRATIONS).expect("base migrée");

        // Assert
        let counts: (i64, i64) = connection
            .query_row(
                "SELECT (SELECT count(*) FROM blocked_apps), (SELECT count(*) FROM controlled_apps)",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("listes lues");
        assert_eq!(counts, (1, 0));
    }

    #[test]
    fn should_keep_memories_when_version_one_base_migrated() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        let path = dir.path().join("profil.sqlite");
        let old = crate::connection::open_file(&path, &MIGRATIONS[..1]).expect("base v1");
        old.execute(
            "INSERT INTO memories (content, created_at_ms, updated_at_ms) VALUES ('thé', 0, 0)",
            [],
        )
        .expect("souvenir écrit");
        drop(old);

        // Act
        let migrated = crate::connection::open_file(&path, MIGRATIONS).expect("base migrée");

        // Assert
        let kept: i64 = migrated
            .query_row("SELECT count(*) FROM memories", [], |row| row.get(0))
            .expect("souvenirs comptés");
        let notes: i64 = migrated
            .query_row("SELECT count(*) FROM notes", [], |row| row.get(0))
            .expect("notes comptées");
        assert_eq!((kept, notes), (1, 0));
    }

    #[test]
    fn should_keep_notes_when_version_two_base_migrated() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        let path = dir.path().join("profil.sqlite");
        let old = crate::connection::open_file(&path, &MIGRATIONS[..2]).expect("base v2");
        old.execute(
            "INSERT INTO notes (body, created_at_ms, updated_at_ms) VALUES ('pain', 0, 0)",
            [],
        )
        .expect("note écrite");
        drop(old);

        // Act
        let migrated = crate::connection::open_file(&path, MIGRATIONS).expect("base migrée");

        // Assert
        let kept: i64 = migrated
            .query_row("SELECT count(*) FROM notes", [], |row| row.get(0))
            .expect("notes comptées");
        let tasks: i64 = migrated
            .query_row("SELECT count(*) FROM tasks", [], |row| row.get(0))
            .expect("tâches comptées");
        assert_eq!((kept, tasks), (1, 0));
    }

    #[test]
    fn should_securely_delete_from_memory_index_when_opened() {
        // Arrange
        let store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        let option: i64 = store
            .connection
            .query_row(
                "SELECT v FROM memories_fts_config WHERE k = 'secure-delete'",
                [],
                |row| row.get(0),
            )
            .expect("option lue");

        // Assert
        assert_eq!(option, 1);
    }

    #[test]
    fn should_hide_body_when_message_formatted_for_debug() {
        // Arrange
        let new_message = message(Role::User, "secret");

        // Act
        let formatted = format!("{new_message:?}");

        // Assert
        assert!(!formatted.contains("secret"));
    }
}
