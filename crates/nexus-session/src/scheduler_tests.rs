//! Tests de l'ordonnanceur des rappels : un faux notificateur garde ce qu'il aurait affiché.

use std::sync::{Arc, Mutex};

use jiff::SignedDuration;
use nexus_core::ProfileId;
use nexus_storage::{AlarmState, ReminderDraft, ReminderId, ReminderState};

use crate::notice::{Notice, NoticeTag, Notifier, NotifyError};
use crate::test_support::{Harness, now, unlocked_harness};

/// Notificateur de test : garde les notifications et les effacements, ou refuse tout.
#[derive(Default)]
pub(crate) struct Recorder {
    pub(crate) shown: Mutex<Vec<Notice>>,
    cleared: Mutex<Vec<ProfileId>>,
    refuse: bool,
}

impl Recorder {
    /// Notificateur dont Windows refuse chaque notification.
    pub(crate) fn refusing() -> Self {
        Self {
            refuse: true,
            ..Self::default()
        }
    }
}

impl Notifier for Recorder {
    fn notify(&self, notice: &Notice, _tag: &NoticeTag) -> Result<(), NotifyError> {
        if self.refuse {
            return Err(NotifyError);
        }
        self.shown
            .lock()
            .expect("verrou libre")
            .push(notice.clone());
        Ok(())
    }

    fn clear_profile(&self, profile: &ProfileId) -> Result<(), NotifyError> {
        self.cleared
            .lock()
            .expect("verrou libre")
            .push(profile.clone());
        Ok(())
    }

    fn clear_all(&self) -> Result<(), NotifyError> {
        Ok(())
    }
}

fn melvyn() -> ProfileId {
    "melvyn".parse().expect("identifiant valide")
}

/// Rappel « appeler Maman » échu depuis `ago`, recopié dans l'index.
pub(crate) async fn due_since(harness: &Harness, ago: SignedDuration) -> ReminderId {
    let session = harness.core.active().await.expect("session ouverte");
    let draft = ReminderDraft {
        text: "appeler Maman".to_owned(),
        due_at: now() - ago,
    };
    let id = session
        .store
        .lock()
        .expect("verrou libre")
        .add_reminder(&draft, now() - SignedDuration::from_hours(1))
        .expect("rappel programmé");
    harness.core.sync_alarms(&session).await;
    id
}

pub(crate) async fn tick(harness: &Harness, recorder: &Arc<Recorder>) {
    let notifier: Arc<dyn Notifier> = Arc::clone(recorder) as Arc<dyn Notifier>;
    harness.core.tick(&notifier).await.expect("réveil fait");
}

pub(crate) fn shown(recorder: &Recorder) -> Vec<Notice> {
    recorder.shown.lock().expect("verrou libre").clone()
}

async fn index_states(harness: &Harness) -> Vec<AlarmState> {
    harness
        .core
        .with_registry(|registry| Ok(registry.alarms_of(&melvyn())?))
        .await
        .expect("index lu")
        .into_iter()
        .map(|alarm| alarm.state)
        .collect()
}

async fn reminder_state(harness: &Harness, id: ReminderId) -> ReminderState {
    let session = harness.core.active().await.expect("session ouverte");
    session
        .store
        .lock()
        .expect("verrou libre")
        .reminder(id)
        .expect("lu")
        .state
}

#[tokio::test]
async fn should_show_text_when_reminder_of_open_profile_is_due() {
    // Arrange
    let harness = unlocked_harness().await;
    due_since(&harness, SignedDuration::from_mins(1)).await;
    let recorder = Arc::new(Recorder::default());

    // Act
    tick(&harness, &recorder).await;

    // Assert
    assert_eq!(
        shown(&recorder),
        [Notice::Open {
            text: "appeler Maman".to_owned(),
            due_at: now() - SignedDuration::from_mins(1),
        }]
    );
}

#[tokio::test]
async fn should_mark_reminder_notified_when_open_profile_notified() {
    // Arrange
    let harness = unlocked_harness().await;
    let id = due_since(&harness, SignedDuration::from_mins(1)).await;
    let recorder = Arc::new(Recorder::default());

    // Act
    tick(&harness, &recorder).await;

    // Assert
    assert_eq!(
        (
            reminder_state(&harness, id).await,
            index_states(&harness).await
        ),
        (ReminderState::Notified, vec![])
    );
}

#[tokio::test]
async fn should_audit_notification_with_reminder_id_when_open_profile_notified() {
    // Arrange
    let harness = unlocked_harness().await;
    let id = due_since(&harness, SignedDuration::from_mins(1)).await;
    let recorder = Arc::new(Recorder::default());

    // Act
    tick(&harness, &recorder).await;

    // Assert
    let session = harness.core.active().await.expect("session ouverte");
    let call_id = format!("reminder:{}", id.as_i64());
    let audited = session
        .store
        .lock()
        .expect("verrou libre")
        .is_call_audited(&call_id);
    assert!(audited.expect("audit lu"));
}

#[tokio::test]
async fn should_refuse_cancellation_when_reminder_already_rang() {
    // Arrange
    let harness = unlocked_harness().await;
    let id = due_since(&harness, SignedDuration::from_mins(1)).await;
    let recorder = Arc::new(Recorder::default());
    tick(&harness, &recorder).await;
    let session = harness.core.active().await.expect("session ouverte");

    // Act
    let cancelled = session
        .store
        .lock()
        .expect("verrou libre")
        .set_reminder_state(id, ReminderState::Cancelled, now());

    // Assert
    assert!(matches!(
        cancelled,
        Err(nexus_storage::StorageError::ReminderChanged)
    ));
}

#[tokio::test]
async fn should_show_profile_name_only_when_profile_locked() {
    // Arrange
    let harness = unlocked_harness().await;
    due_since(&harness, SignedDuration::from_mins(1)).await;
    harness
        .core
        .lock_profile()
        .await
        .expect("profil verrouillé");
    let recorder = Arc::new(Recorder::default());

    // Act
    tick(&harness, &recorder).await;

    // Assert
    assert_eq!(
        shown(&recorder),
        [Notice::Locked {
            name: "Melvyn".to_owned(),
            due_at: now() - SignedDuration::from_mins(1),
        }]
    );
}

#[tokio::test]
async fn should_note_notification_in_index_when_profile_locked() {
    // Arrange
    let harness = unlocked_harness().await;
    due_since(&harness, SignedDuration::from_mins(1)).await;
    harness
        .core
        .lock_profile()
        .await
        .expect("profil verrouillé");
    let recorder = Arc::new(Recorder::default());

    // Act
    tick(&harness, &recorder).await;

    // Assert
    assert_eq!(index_states(&harness).await, [AlarmState::Notified]);
}

#[tokio::test]
async fn should_not_ring_twice_when_ticked_again() {
    // Arrange
    let harness = unlocked_harness().await;
    due_since(&harness, SignedDuration::from_mins(1)).await;
    harness
        .core
        .lock_profile()
        .await
        .expect("profil verrouillé");
    let recorder = Arc::new(Recorder::default());
    tick(&harness, &recorder).await;

    // Act
    tick(&harness, &recorder).await;

    // Assert
    assert_eq!(shown(&recorder).len(), 1);
}

#[tokio::test]
async fn should_mark_reminder_missed_when_more_than_five_minutes_late() {
    // Arrange
    let harness = unlocked_harness().await;
    let id = due_since(&harness, SignedDuration::from_mins(6)).await;
    let recorder = Arc::new(Recorder::default());

    // Act
    tick(&harness, &recorder).await;

    // Assert
    assert_eq!(reminder_state(&harness, id).await, ReminderState::Missed);
}

#[tokio::test]
async fn should_note_failure_when_system_refuses_notification() {
    // Arrange
    let harness = unlocked_harness().await;
    due_since(&harness, SignedDuration::from_mins(1)).await;
    harness
        .core
        .lock_profile()
        .await
        .expect("profil verrouillé");
    let recorder = Arc::new(Recorder {
        refuse: true,
        ..Recorder::default()
    });

    // Act
    tick(&harness, &recorder).await;

    // Assert
    assert_eq!(index_states(&harness).await, [AlarmState::Failed]);
}

#[tokio::test]
async fn should_stay_silent_when_reminder_cancelled_after_indexing() {
    // Arrange
    let harness = unlocked_harness().await;
    let id = due_since(&harness, SignedDuration::from_mins(1)).await;
    let session = harness.core.active().await.expect("session ouverte");
    session
        .store
        .lock()
        .expect("verrou libre")
        .set_reminder_state(id, ReminderState::Cancelled, now())
        .expect("annulé");
    let recorder = Arc::new(Recorder::default());

    // Act
    tick(&harness, &recorder).await;

    // Assert
    assert!(shown(&recorder).is_empty());
}

#[tokio::test]
async fn should_drop_index_entry_when_reminder_cancelled_after_indexing() {
    // Arrange
    let harness = unlocked_harness().await;
    let id = due_since(&harness, SignedDuration::from_mins(1)).await;
    let session = harness.core.active().await.expect("session ouverte");
    session
        .store
        .lock()
        .expect("verrou libre")
        .set_reminder_state(id, ReminderState::Cancelled, now())
        .expect("annulé");
    let recorder = Arc::new(Recorder::default());

    // Act
    tick(&harness, &recorder).await;

    // Assert
    assert!(index_states(&harness).await.is_empty());
}

#[tokio::test]
async fn should_yield_without_ringing_when_profile_change_in_progress() {
    // Arrange
    let harness = unlocked_harness().await;
    due_since(&harness, SignedDuration::from_mins(1)).await;
    let recorder = Arc::new(Recorder::default());
    let changing = harness.core.session.lock().await;

    // Act
    let notifier: Arc<dyn Notifier> = Arc::clone(&recorder) as Arc<dyn Notifier>;
    let next = harness.core.tick(&notifier).await.expect("réveil fait");
    drop(changing);

    // Assert
    assert_eq!((next, shown(&recorder)), (Some(now()), vec![]));
}

#[tokio::test]
async fn should_give_next_due_instant_when_reminder_still_ahead() {
    // Arrange
    let harness = unlocked_harness().await;
    due_since(&harness, SignedDuration::from_mins(-30)).await;
    let notifier: Arc<dyn Notifier> = Arc::new(Recorder::default());

    // Act
    let next = harness.core.tick(&notifier).await.expect("réveil fait");

    // Assert
    assert_eq!(next, Some(now() + SignedDuration::from_mins(30)));
}

#[tokio::test]
async fn should_clear_profile_notifications_when_profile_locked() {
    // Arrange
    let harness = unlocked_harness().await;
    let recorder = Arc::new(Recorder::default());
    harness
        .core
        .attach_notifier(Arc::clone(&recorder) as Arc<dyn Notifier>)
        .await;

    // Act
    harness
        .core
        .lock_profile()
        .await
        .expect("profil verrouillé");

    // Assert
    assert_eq!(*recorder.cleared.lock().expect("verrou libre"), [melvyn()]);
}

#[tokio::test]
async fn should_mark_reminder_missed_when_system_refuses_open_profile_notification() {
    // Arrange
    let harness = unlocked_harness().await;
    let id = due_since(&harness, SignedDuration::from_mins(1)).await;
    let recorder = Arc::new(Recorder {
        refuse: true,
        ..Recorder::default()
    });

    // Act
    tick(&harness, &recorder).await;

    // Assert
    assert_eq!(reminder_state(&harness, id).await, ReminderState::Missed);
}
