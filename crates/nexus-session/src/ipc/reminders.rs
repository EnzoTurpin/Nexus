//! Rappels manqués, montrés à l'ouverture du profil (ADR-0016, D7).

use nexus_storage::Reminder;
use serde::Serialize;

/// Rappel manqué. Il cite un texte de l'utilisateur : pas de `Debug`.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissedReminderDto {
    pub id: i64,
    pub text: String,
    /// Instant prévu, RFC 3339, en UTC.
    pub due_at: String,
}

impl From<Reminder> for MissedReminderDto {
    fn from(reminder: Reminder) -> Self {
        Self {
            id: reminder.id.as_i64(),
            text: reminder.draft.text,
            due_at: reminder.draft.due_at.to_string(),
        }
    }
}

/// Rappels manqués pas encore vus.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissedRemindersDto {
    /// Nombre total, qui peut dépasser celui des rappels rendus.
    pub total: u32,
    /// Du plus récent au plus ancien.
    pub reminders: Vec<MissedReminderDto>,
}
