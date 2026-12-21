//! Historique de la conversation ouverte, montré au déverrouillage (étape 5c).

use nexus_storage::{HistoryEntry, Role};
use serde::Serialize;

/// Message de l'historique. Il cite le texte de la conversation : pas de `Debug`.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntryDto {
    /// Rang dans la conversation, unique : l'interface s'en sert comme clé.
    pub seq: i64,
    /// `user` ou `assistant`.
    pub role: &'static str,
    /// Instant RFC 3339, en UTC.
    pub at: String,
    pub text: String,
    /// Le texte a été coupé : l'interface le signale.
    pub truncated: bool,
}

impl HistoryEntryDto {
    /// Entrée à montrer, ou rien pour un rôle que l'historique n'affiche pas.
    #[must_use]
    pub fn from_entry(entry: HistoryEntry) -> Option<Self> {
        let role = match entry.role {
            Role::User => "user",
            Role::Assistant => "assistant",
            Role::System => return None,
        };
        Some(Self {
            seq: entry.seq.get(),
            role,
            at: entry.created_at.to_string(),
            text: entry.text,
            truncated: entry.truncated,
        })
    }
}

#[cfg(test)]
mod tests {
    use nexus_storage::Seq;

    use super::*;

    #[test]
    fn should_skip_entry_when_role_is_system() {
        // Arrange
        let entry = HistoryEntry {
            seq: Seq::default(),
            role: Role::System,
            created_at: jiff::Timestamp::UNIX_EPOCH,
            text: "Nous sommes lundi.".to_owned(),
            truncated: false,
        };

        // Act
        let shown = HistoryEntryDto::from_entry(entry);

        // Assert
        assert!(shown.is_none());
    }
}
