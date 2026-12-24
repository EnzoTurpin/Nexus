//! Notifications Windows des rappels (ADR-0016, D5), appelées seulement depuis Rust : la webview
//! n'a aucun accès aux notifications.

use std::sync::Arc;

use nexus_core::{ProfileId, paris_time};
use nexus_session::{AppCore, Notice, NoticeSubject, NoticeTag, Notifier, NotifyError};
use tauri::{AppHandle, Manager as _, Runtime};

use crate::install;
use crate::labels::{
    MISSED_HINT, MISSED_MANY_FOR, MISSED_ONE_FOR, REMINDER_DATE_FORMAT, REMINDER_FOR,
    REMINDER_SCHEDULED_FOR, REMINDER_TITLE, ROUTINE_DONE, ROUTINE_HINT, ROUTINE_STOPPED,
    ROUTINE_TITLE,
};
use crate::toast::Toaster;

/// Lance l'ordonnanceur des rappels pour toute la vie de l'application.
pub fn start<R: Runtime>(app: &AppHandle<R>) {
    let toaster = Toaster::new(&app.config().identifier, install::is_installed());
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Some(core) = app.try_state::<AppCore>() else {
            tracing::error!("ordonnanceur des rappels non lancé : cœur absent");
            return;
        };
        core.run_scheduler(Arc::new(WindowsNotifier { toaster }))
            .await;
    });
}

/// Étiquette de l'annonce des rappels manqués, distincte des identifiants de rappels, qui sont
/// des nombres.
const MISSED_TAG: &str = "missed";
/// Début de l'étiquette d'une routine, suivi de son identifiant.
const ROUTINE_TAG: &str = "routine-";

/// Notificateur branché sur les notifications de Windows.
struct WindowsNotifier {
    toaster: Toaster,
}

impl Notifier for WindowsNotifier {
    fn notify(&self, notice: &Notice, tag: &NoticeTag) -> Result<(), NotifyError> {
        let [first, second] = notice_lines(notice);
        let subject = match tag.subject {
            NoticeSubject::Reminder(id) => id.as_i64().to_string(),
            NoticeSubject::MissedReminders => MISSED_TAG.to_owned(),
            NoticeSubject::Routine(id) => format!("{ROUTINE_TAG}{}", id.as_i64()),
        };
        let title = match notice {
            Notice::RoutineDone | Notice::RoutineStopped => ROUTINE_TITLE,
            _ => REMINDER_TITLE,
        };
        self.toaster
            .show([title, &first, &second], tag.profile.as_str(), &subject)
            .map_err(|error| refused(&error, "notification refusée"))
    }

    fn clear_profile(&self, profile: &ProfileId) -> Result<(), NotifyError> {
        self.toaster
            .clear_group(profile.as_str())
            .map_err(|error| refused(&error, "notifications du profil non effacées"))
    }

    fn clear_all(&self) -> Result<(), NotifyError> {
        self.toaster
            .clear_all()
            .map_err(|error| refused(&error, "notifications non effacées"))
    }
}

fn refused(error: &windows::core::Error, event: &'static str) -> NotifyError {
    tracing::warn!(code = %error.code(), event);
    NotifyError
}

/// Lignes de la notification : le texte du rappel pour le profil ouvert, le nom du profil
/// sinon, puis la date prévue ; pour des rappels manqués, leur nombre et le nom du profil.
fn notice_lines(notice: &Notice) -> [String; 2] {
    let (first_line, due_at) = match notice {
        Notice::Open { text, due_at } => (text.clone(), due_at),
        Notice::Locked { name, due_at } => (format!("{REMINDER_FOR} {name}"), due_at),
        Notice::RoutineDone => return [ROUTINE_DONE.to_owned(), ROUTINE_HINT.to_owned()],
        Notice::RoutineStopped => return [ROUTINE_STOPPED.to_owned(), ROUTINE_HINT.to_owned()],
        Notice::Missed { name, count } => {
            let first_line = match count {
                1 => format!("{MISSED_ONE_FOR} {name}"),
                _ => format!("{count} {MISSED_MANY_FOR} {name}"),
            };
            return [first_line, MISSED_HINT.to_owned()];
        }
    };
    let scheduled = paris_time(*due_at).strftime(REMINDER_DATE_FORMAT);
    [first_line, format!("{REMINDER_SCHEDULED_FOR} {scheduled}")]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_show_reminder_text_when_profile_open() {
        // Arrange
        let notice = Notice::Open {
            text: "appeler Maman".to_owned(),
            due_at: "2026-12-24T08:00:00Z".parse().expect("instant valide"),
        };

        // Act
        let lines = notice_lines(&notice);

        // Assert
        assert_eq!(lines, ["appeler Maman", "Programmé pour le 24/12 à 09:00"]);
    }

    #[test]
    fn should_show_count_and_profile_name_when_reminders_missed() {
        // Arrange
        let notice = Notice::Missed {
            name: "Melvyn".to_owned(),
            count: 3,
        };

        // Act
        let lines = notice_lines(&notice);

        // Assert
        assert_eq!(
            lines,
            ["3 rappels manqués pour Melvyn", "Ouvre NEXUS pour les voir"]
        );
    }

    #[test]
    fn should_use_singular_when_one_reminder_missed() {
        // Arrange
        let notice = Notice::Missed {
            name: "Melvyn".to_owned(),
            count: 1,
        };

        // Act
        let [first, _] = notice_lines(&notice);

        // Assert
        assert_eq!(first, "1 rappel manqué pour Melvyn");
    }

    #[test]
    fn should_show_profile_name_only_when_profile_locked() {
        // Arrange
        let notice = Notice::Locked {
            name: "Melvyn".to_owned(),
            due_at: "2026-12-24T08:00:00Z".parse().expect("instant valide"),
        };

        // Act
        let lines = notice_lines(&notice);

        // Assert
        assert_eq!(
            lines,
            ["Rappel pour Melvyn", "Programmé pour le 24/12 à 09:00"]
        );
    }
}
