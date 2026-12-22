//! Ordonnanceur des rappels (ADR-0016, D5 et D6). Il lit l'index commun des échéances, qui ne
//! contient aucun texte : pour le profil ouvert, la notification montre le texte du rappel, lu
//! dans sa base ; pour un profil verrouillé, seulement « Rappel pour <nom> ». Les rappels manqués
//! sont annoncés ensemble, une notification par profil.
//!
//! L'index n'est pas une source de confiance : la lecture est bornée, et un rappel du profil
//! ouvert qui n'est plus en attente dans sa base ne sonne pas.

use std::sync::Arc;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use nexus_core::ProfileId;
use nexus_storage::{Alarm, AlarmState, ProfileStore, ReminderState, StorageError};

use crate::core::{AppCore, Session, blocking, lock};
use crate::error::SessionError;
use crate::notice::{Notice, NoticeTag, Notifier};
use crate::reminder_audit::record_notification;

/// Une échéance dépassée de plus de cinq minutes est manquée : l'application était éteinte ou
/// en veille.
pub const LATE_AFTER: SignedDuration = SignedDuration::from_mins(5);
/// L'ordonnanceur se réveille au moins chaque minute, pour suivre un saut d'horloge ou une
/// sortie de veille.
pub const MAX_SLEEP: Duration = Duration::from_secs(60);
/// Attente minimale entre deux réveils : une sonnerie qui échoue sans cesse ne fait pas tourner
/// la boucle à vide.
pub const MIN_SLEEP: Duration = Duration::from_secs(1);
/// Sonneries traitées au plus par réveil.
const MAX_PER_TICK: u32 = 20;

impl AppCore {
    /// Boucle de l'ordonnanceur : traite les échéances atteintes, puis dort jusqu'à la suivante,
    /// au plus [`MAX_SLEEP`], ou jusqu'à ce qu'un rappel change.
    pub async fn run_scheduler(&self, notifier: Arc<dyn Notifier>) {
        self.attach_notifier(Arc::clone(&notifier)).await;
        if let Err(error) = self.announce_interrupted(&notifier).await {
            tracing::warn!(%error, "sonneries interrompues non reprises");
        }
        loop {
            let next = match self.tick(&notifier).await {
                Ok(next) => next,
                Err(error) => {
                    tracing::warn!(%error, "réveil de l'ordonnanceur en échec");
                    None
                }
            };
            let wait = wait_before(next, self.clock.now());
            tokio::select! {
                () = tokio::time::sleep(wait) => {}
                () = self.alarms_changed.notified() => {}
            }
        }
    }

    /// Un réveil : recopie l'index du profil ouvert, fait sonner les échéances atteintes et rend
    /// l'instant de la prochaine.
    ///
    /// # Errors
    ///
    /// [`SessionError`] si le registre est illisible.
    pub async fn tick(
        &self,
        notifier: &Arc<dyn Notifier>,
    ) -> Result<Option<Timestamp>, SessionError> {
        let _alarms = self.alarm_lock.lock().await;
        // La session reste tenue pendant tout le réveil : aucun profil ne se verrouille pendant
        // qu'une notification montre son texte. Elle est demandée sans attendre, car un changement
        // de profil la tient en attendant le verrou des rappels : ce réveil lui cède la place et
        // reviendra.
        let Ok(slot) = self.session.try_lock() else {
            return Ok(Some(self.clock.now()));
        };
        let active = slot.clone();
        if let Some(session) = &active {
            self.sync_alarms_locked(session).await;
        }
        let now = self.clock.now();
        let due = self
            .with_registry(move |registry| Ok(registry.due_alarms(now, MAX_PER_TICK)?))
            .await?;
        self.ring_all(&due, active.as_ref(), notifier, now).await;
        let next = self
            .with_registry(|registry| Ok(registry.next_alarm()?))
            .await;
        drop(slot);
        next
    }

    /// Fait sonner chaque échéance de `due`, puis annonce en une fois les rappels manqués de chaque
    /// profil.
    async fn ring_all(
        &self,
        due: &[Alarm],
        active: Option<&Arc<Session>>,
        notifier: &Arc<dyn Notifier>,
        now: Timestamp,
    ) {
        let open_for = |profile: &ProfileId| active.filter(|session| session.profile == *profile);
        let mut missed: Vec<&ProfileId> = Vec::new();
        for alarm in due {
            match self
                .ring(alarm, open_for(&alarm.profile), notifier, now)
                .await
            {
                Ok(Some(AlarmState::Missed)) if !missed.contains(&&alarm.profile) => {
                    missed.push(&alarm.profile);
                }
                Ok(_) => {}
                Err(error) => {
                    tracing::warn!(%error, "sonnerie d'un rappel en échec");
                    self.fail_alarm(alarm).await;
                }
            }
        }
        for profile in missed {
            if let Err(error) = self
                .notify_missed(profile, open_for(profile), notifier)
                .await
            {
                tracing::warn!(%error, "rappels manqués non annoncés");
            }
        }
    }

    /// Note en échec une sonnerie restée « en cours » après une erreur : elle sera signalée comme
    /// manquée plutôt que gardée en suspens.
    async fn fail_alarm(&self, alarm: &Alarm) {
        if let Err(error) = self
            .move_alarm(alarm, AlarmState::Firing, AlarmState::Failed)
            .await
        {
            tracing::warn!(%error, "sonnerie en échec non notée");
        }
    }

    /// Fait sonner `alarm` : l'intention est notée avant d'appeler Windows, puis l'issue. L'appel
    /// à Windows se fait sous le verrou des rappels : une recopie attend au plus son retour. Rend
    /// l'issue, ou rien si le rappel ne devait plus sonner.
    async fn ring(
        &self,
        alarm: &Alarm,
        open: Option<&Arc<Session>>,
        notifier: &Arc<dyn Notifier>,
        now: Timestamp,
    ) -> Result<Option<AlarmState>, SessionError> {
        if !self
            .move_alarm(alarm, AlarmState::Pending, AlarmState::Firing)
            .await?
        {
            return Ok(None);
        }
        let outcome = match self.notice_for(alarm, open, now).await? {
            None => {
                self.drop_alarm(alarm).await?;
                return Ok(None);
            }
            Some(None) => AlarmState::Missed,
            Some(Some(notice)) => show(notifier, notice, NoticeTag::of(alarm)).await?,
        };
        match open {
            Some(session) => {
                record_in_profile(session, alarm, outcome, self.clock.now()).await?;
                self.drop_alarm(alarm).await?;
            }
            None => {
                self.move_alarm(alarm, AlarmState::Firing, outcome).await?;
            }
        }
        Ok(Some(outcome))
    }

    /// Notification à montrer : `None` si le rappel ne doit plus sonner, `Some(None)` s'il est
    /// manqué.
    async fn notice_for(
        &self,
        alarm: &Alarm,
        open: Option<&Arc<Session>>,
        now: Timestamp,
    ) -> Result<Option<Option<Notice>>, SessionError> {
        let late = now.duration_since(alarm.due_at) > LATE_AFTER;
        let Some(session) = open else {
            if late {
                return Ok(Some(None));
            }
            let profile = alarm.profile.clone();
            let name = self
                .with_registry(move |registry| Ok(registry.get(&profile)?.display_name))
                .await?;
            return Ok(Some(Some(Notice::Locked {
                name: name.as_str().to_owned(),
                due_at: alarm.due_at,
            })));
        };
        let store = Arc::clone(&session.store);
        let alarm = alarm.clone();
        blocking(move || claim_reminder(&mut *lock(&store)?, &alarm, late, now)).await
    }

    async fn move_alarm(
        &self,
        alarm: &Alarm,
        from: AlarmState,
        to: AlarmState,
    ) -> Result<bool, SessionError> {
        let alarm = alarm.clone();
        let now = self.clock.now();
        self.with_registry(move |registry| Ok(registry.move_alarm(&alarm, from, to, now)?))
            .await
    }

    async fn drop_alarm(&self, alarm: &Alarm) -> Result<(), SessionError> {
        let alarm = alarm.clone();
        self.with_registry(move |registry| Ok(registry.remove_alarm(&alarm)?))
            .await
    }
}

/// Affiche `notice` hors du fil asynchrone, et rend l'issue à noter.
pub(crate) async fn show(
    notifier: &Arc<dyn Notifier>,
    notice: Notice,
    tag: NoticeTag,
) -> Result<AlarmState, SessionError> {
    let notifier = Arc::clone(notifier);
    blocking(move || {
        Ok(match notifier.notify(&notice, &tag) {
            Ok(()) => AlarmState::Notified,
            Err(error) => {
                tracing::warn!(%error, "notification d'un rappel non affichée");
                AlarmState::Failed
            }
        })
    })
    .await
}

/// Réserve le rappel du profil ouvert avant d'appeler Windows : il passe de « en attente » à
/// « notifié » (ou « manqué » s'il est en retard) d'un seul coup. Une annulation qui arrive
/// ensuite apprend que le rappel a déjà sonné ; un rappel annulé, déplacé ou supprimé avant ne
/// sonne pas (`None`).
fn claim_reminder(
    store: &mut ProfileStore,
    alarm: &Alarm,
    late: bool,
    now: Timestamp,
) -> Result<Option<Option<Notice>>, SessionError> {
    let reminder = match store.reminder(alarm.reminder) {
        Ok(reminder) => reminder,
        Err(StorageError::ReminderNotFound) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if reminder.state != ReminderState::Pending || reminder.draft.due_at != alarm.due_at {
        return Ok(None);
    }
    let state = if late {
        ReminderState::Missed
    } else {
        ReminderState::Notified
    };
    match store.set_reminder_state(alarm.reminder, state, now) {
        Ok(()) => {}
        Err(StorageError::ReminderChanged | StorageError::ReminderNotFound) => return Ok(None),
        Err(error) => return Err(error.into()),
    }
    if late {
        return Ok(Some(None));
    }
    Ok(Some(Some(Notice::Open {
        text: reminder.draft.text,
        due_at: alarm.due_at,
    })))
}

/// Consigne l'issue de la sonnerie dans l'audit du profil ouvert, réservé par
/// [`claim_reminder`] ; si Windows a refusé la notification, le rappel passe de sonné à manqué,
/// pour être signalé.
async fn record_in_profile(
    session: &Session,
    alarm: &Alarm,
    outcome: AlarmState,
    now: Timestamp,
) -> Result<(), SessionError> {
    let store = Arc::clone(&session.store);
    let id = alarm.reminder;
    blocking(move || {
        let mut store = lock(&store)?;
        if outcome == AlarmState::Failed {
            store.mark_reminder_unnotified(id, now)?;
        }
        Ok(record_notification(&mut store, id, outcome, now)?)
    })
    .await
}

/// Attente avant le prochain réveil : jusqu'à `next`, entre [`MIN_SLEEP`] et [`MAX_SLEEP`].
fn wait_before(next: Option<Timestamp>, now: Timestamp) -> Duration {
    let Some(next) = next else {
        return MAX_SLEEP;
    };
    let until = next.duration_since(now);
    if until.is_negative() {
        return MIN_SLEEP;
    }
    until.unsigned_abs().clamp(MIN_SLEEP, MAX_SLEEP)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(seconds: i64) -> Timestamp {
        Timestamp::UNIX_EPOCH + SignedDuration::from_secs(seconds)
    }

    #[test]
    fn should_wait_until_next_alarm_when_it_is_close() {
        // Act
        let wait = wait_before(Some(at(30)), at(0));

        // Assert
        assert_eq!(wait, Duration::from_secs(30));
    }

    #[test]
    fn should_wait_one_minute_at_most_when_next_alarm_is_far() {
        // Act
        let wait = wait_before(Some(at(3_600)), at(0));

        // Assert
        assert_eq!(wait, MAX_SLEEP);
    }

    #[test]
    fn should_wait_one_second_when_next_alarm_already_reached() {
        // Act
        let wait = wait_before(Some(at(0)), at(10));

        // Assert
        assert_eq!(wait, MIN_SLEEP);
    }
}
