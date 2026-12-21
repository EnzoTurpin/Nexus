//! Base d'un profil (ADR-0006) : conversations, mémoire, audit et consommation.

mod audit;
mod audit_log;
mod audited;
mod configuration;
mod context;
mod conversation;
mod history;
mod memory;
mod memory_guarded;
mod memory_search;
mod messages;
mod usage;

use std::fmt;
use std::path::Path;

use rusqlite::Connection;

pub use audit::{ActionOutcome, AuditEntry, UserResponse};
pub use audit_log::AuditRecord;
pub use context::{RequestContext, StoredMessage};
pub use history::HistoryEntry;
pub use memory::{Memory, MemoryId};
pub use usage::UsageRecord;

use crate::connection;
use crate::error::StorageError;
use crate::paths::profile_path;
use crate::registry::UnlockedProfile;

const MIGRATIONS: &[&str] = &[include_str!("../schema/profile_v1.sql")];

/// Base SQLite d'un profil.
pub struct ProfileStore {
    connection: Connection,
}

impl ProfileStore {
    /// Ouvre ou crée la base du profil déverrouillé, dans le dossier de données.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si le dossier ou la base est inaccessible, ou si son schéma est trop
    /// récent.
    pub fn open(data_dir: &Path, unlocked: &UnlockedProfile) -> Result<Self, StorageError> {
        let path = profile_path(data_dir, unlocked.id());
        let connection = connection::open_file(&path, MIGRATIONS)?;
        Ok(Self { connection })
    }

    /// Ouvre une base de profil vide en mémoire.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si SQLite échoue.
    pub fn open_in_memory() -> Result<Self, StorageError> {
        let connection = connection::open_memory(MIGRATIONS)?;
        Ok(Self { connection })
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
    fn should_reach_schema_version_one_when_opened() {
        // Arrange
        let store = ProfileStore::open_in_memory().expect("base ouverte");

        // Act
        let version: i64 = store
            .connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("version lue");

        // Assert
        assert_eq!(version, 1);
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
