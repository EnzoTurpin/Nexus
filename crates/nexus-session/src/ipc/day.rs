//! Repères du jour, montrés autour du noyau (ADR-0021, D8).

use nexus_storage::Reminder;
use serde::Serialize;

/// Prochain rappel. Il cite un texte de l'utilisateur : pas de `Debug`.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NextReminderDto {
    pub text: String,
    /// Instant prévu, RFC 3339, en UTC.
    pub due_at: String,
}

impl From<Reminder> for NextReminderDto {
    fn from(reminder: Reminder) -> Self {
        Self {
            text: reminder.draft.text,
            due_at: reminder.draft.due_at.to_string(),
        }
    }
}

/// Prochain rappel et tâches à faire du profil ouvert.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DaySummaryDto {
    pub next_reminder: Option<NextReminderDto>,
    pub open_tasks: u32,
    /// Échéance la plus proche parmi les tâches à faire (AAAA-MM-JJ) ; `None` si aucune n'en a.
    pub next_task_due: Option<String>,
}
