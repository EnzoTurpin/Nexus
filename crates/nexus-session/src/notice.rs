//! Notifications des rappels (ADR-0016, D5) : ce qu'elles disent, et leur effacement quand le
//! profil se verrouille, pour qu'un texte ne reste pas lisible dans Windows.

use std::fmt;
use std::sync::Arc;

use jiff::Timestamp;
use nexus_core::ProfileId;
use nexus_storage::{Alarm, ReminderId, RoutineId};

use crate::core::{AppCore, blocking};

/// Ce que la notification doit dire. Le texte d'un rappel n'est jamais journalisé.
#[derive(Clone, PartialEq, Eq)]
pub enum Notice {
    /// Rappel du profil ouvert : son texte.
    Open { text: String, due_at: Timestamp },
    /// Rappel d'un profil verrouillé : le nom du profil seulement.
    Locked { name: String, due_at: Timestamp },
    /// Une routine a fini : rien de sa demande ni de sa réponse.
    RoutineDone,
    /// Une routine s'est arrêtée avant la fin.
    RoutineStopped,
    /// Rappels manqués d'un profil : leur nombre seulement, même si le profil est ouvert.
    Missed { name: String, count: u32 },
}

impl fmt::Debug for Notice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open { due_at, .. } => write!(formatter, "Open({due_at})"),
            Self::Locked { due_at, .. } => write!(formatter, "Locked({due_at})"),
            Self::RoutineDone => formatter.write_str("RoutineDone"),
            Self::RoutineStopped => formatter.write_str("RoutineStopped"),
            Self::Missed { count, .. } => write!(formatter, "Missed({count})"),
        }
    }
}

/// Identifiants techniques d'une notification : son profil, qui permet de les effacer toutes
/// au verrouillage, et son sujet. Une notification remplace celle qui porte les mêmes identifiants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeTag {
    pub profile: ProfileId,
    pub subject: NoticeSubject,
}

/// Ce dont parle une notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeSubject {
    Reminder(ReminderId),
    /// Annonce groupée des rappels manqués.
    MissedReminders,
    Routine(RoutineId),
}

impl NoticeTag {
    pub(crate) fn of(alarm: &Alarm) -> Self {
        Self {
            profile: alarm.profile.clone(),
            subject: NoticeSubject::Reminder(alarm.reminder),
        }
    }

    pub(crate) fn missed(profile: &ProfileId) -> Self {
        Self {
            profile: profile.clone(),
            subject: NoticeSubject::MissedReminders,
        }
    }

    pub(crate) fn routine(profile: &ProfileId, id: RoutineId) -> Self {
        Self {
            profile: profile.clone(),
            subject: NoticeSubject::Routine(id),
        }
    }
}

/// Le système a refusé l'opération sur ses notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("notification refusée par le système")]
pub struct NotifyError;

/// Notifications du système.
pub trait Notifier: Send + Sync {
    /// Affiche `notice`, marquée de `tag`.
    ///
    /// # Errors
    ///
    /// [`NotifyError`] si le système refuse la notification.
    fn notify(&self, notice: &Notice, tag: &NoticeTag) -> Result<(), NotifyError>;

    /// Efface les notifications de `profile` encore affichées ou gardées par le système.
    ///
    /// # Errors
    ///
    /// [`NotifyError`] si le système refuse l'effacement.
    fn clear_profile(&self, profile: &ProfileId) -> Result<(), NotifyError>;

    /// Efface toutes les notifications de NEXUS.
    ///
    /// # Errors
    ///
    /// [`NotifyError`] si le système refuse l'effacement.
    fn clear_all(&self) -> Result<(), NotifyError>;
}

impl AppCore {
    /// Branche `notifier`, puis efface les notifications d'une exécution précédente : aucun
    /// profil n'est encore ouvert, un texte resté là après un arrêt brutal disparaît.
    pub(crate) async fn attach_notifier(&self, notifier: Arc<dyn Notifier>) {
        if self.notifier.set(Arc::clone(&notifier)).is_err() {
            tracing::warn!("notificateur déjà branché");
        }
        let cleared = blocking(move || Ok(notifier.clear_all())).await;
        log_clearing(cleared);
    }

    /// Efface toutes les notifications de NEXUS, à la sortie de l'application.
    pub async fn clear_all_notices(&self) {
        let Some(notifier) = self.notifier.get().map(Arc::clone) else {
            return;
        };
        let cleared = blocking(move || Ok(notifier.clear_all())).await;
        log_clearing(cleared);
    }

    /// Efface les notifications de `profile`, qui se ferme.
    pub(crate) async fn clear_notices(&self, profile: &ProfileId) {
        let Some(notifier) = self.notifier.get().map(Arc::clone) else {
            return;
        };
        let profile = profile.clone();
        let cleared = blocking(move || Ok(notifier.clear_profile(&profile))).await;
        log_clearing(cleared);
    }
}

fn log_clearing(cleared: Result<Result<(), NotifyError>, crate::error::SessionError>) {
    match cleared {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::warn!(%error, "notifications non effacées"),
        Err(error) => tracing::warn!(%error, "effacement des notifications interrompu"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_hide_text_when_notice_formatted_for_debug() {
        // Arrange
        let notice = Notice::Open {
            text: "code secret".to_owned(),
            due_at: Timestamp::UNIX_EPOCH,
        };

        // Act
        let shown = format!("{notice:?}");

        // Assert
        assert!(!shown.contains("secret"));
    }
}
