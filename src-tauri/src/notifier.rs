//! Notifications Windows des rappels (ADR-0016, D5), appelées seulement depuis Rust : la webview
//! n'a aucun accès aux notifications.

use std::sync::Arc;

use nexus_core::{ProfileId, paris_time};
use nexus_session::{AppCore, Notice, NoticeTag, Notifier, NotifyError};
use tauri::{AppHandle, Manager as _, Runtime};

use crate::labels::{REMINDER_DATE_FORMAT, REMINDER_FOR, REMINDER_SCHEDULED_FOR, REMINDER_TITLE};
use crate::toast::Toaster;

/// Lance l'ordonnanceur des rappels pour toute la vie de l'application.
pub fn start<R: Runtime>(app: &AppHandle<R>) {
    let toaster = Toaster::new(&app.config().identifier, is_installed());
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

/// Vrai pour l'application installée : Windows ne connaît son identifiant que par le raccourci
/// créé à l'installation. Même règle que le plugin de notification de Tauri.
fn is_installed() -> bool {
    let Ok(exe) = tauri::utils::platform::current_exe() else {
        return false;
    };
    let in_build_dir = exe
        .parent()
        .is_some_and(|dir| dir.ends_with("target/debug") || dir.ends_with("target/release"));
    !in_build_dir
}

/// Notificateur branché sur les notifications de Windows.
struct WindowsNotifier {
    toaster: Toaster,
}

impl Notifier for WindowsNotifier {
    fn notify(&self, notice: &Notice, tag: &NoticeTag) -> Result<(), NotifyError> {
        let [first, second] = notice_lines(notice);
        let reminder = tag.reminder.as_i64().to_string();
        self.toaster
            .show(
                [REMINDER_TITLE, &first, &second],
                tag.profile.as_str(),
                &reminder,
            )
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
/// sinon, puis la date prévue.
fn notice_lines(notice: &Notice) -> [String; 2] {
    let (first_line, due_at) = match notice {
        Notice::Open { text, due_at } => (text.clone(), due_at),
        Notice::Locked { name, due_at } => (format!("{REMINDER_FOR} {name}"), due_at),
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
