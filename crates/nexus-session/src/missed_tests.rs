//! Tests des rappels manqués : annonce groupée, puis liste montrée dans NEXUS.

use std::sync::Arc;

use jiff::SignedDuration;
use nexus_storage::{AlarmState, ReminderId, ReminderState};

use crate::error::SessionError;
use crate::ipc::MissedRemindersDto;
use crate::missed::MISSED_LIMIT;
use crate::notice::{Notice, Notifier};
use crate::scheduler_tests::{Recorder, due_since, shown, tick};
use crate::test_support::{Harness, harness, now, pin, unlocked_harness};

const LATE: SignedDuration = SignedDuration::from_mins(6);

async fn missed(harness: &Harness) -> MissedRemindersDto {
    harness.core.missed_reminders().await.expect("manqués lus")
}

fn ids(missed: &MissedRemindersDto) -> Vec<ReminderId> {
    missed
        .reminders
        .iter()
        .map(|reminder| ReminderId::from_raw(reminder.id))
        .collect()
}

fn announced(count: u32) -> Notice {
    Notice::Missed {
        name: "Melvyn".to_owned(),
        count,
    }
}

async fn lock(harness: &Harness) {
    harness
        .core
        .lock_profile()
        .await
        .expect("profil verrouillé");
}

#[tokio::test]
async fn should_announce_once_without_text_when_open_profile_missed_several() {
    // Arrange
    let harness = unlocked_harness().await;
    due_since(&harness, LATE).await;
    due_since(&harness, LATE).await;
    let recorder = Arc::new(Recorder::default());

    // Act
    tick(&harness, &recorder).await;

    // Assert
    assert_eq!(shown(&recorder), [announced(2)]);
}

#[tokio::test]
async fn should_announce_once_when_locked_profile_missed_several() {
    // Arrange
    let harness = unlocked_harness().await;
    due_since(&harness, LATE).await;
    due_since(&harness, LATE).await;
    lock(&harness).await;
    let recorder = Arc::new(Recorder::default());

    // Act
    tick(&harness, &recorder).await;

    // Assert
    assert_eq!(shown(&recorder), [announced(2)]);
}

#[tokio::test]
async fn should_not_announce_again_when_nothing_new_missed() {
    // Arrange
    let harness = unlocked_harness().await;
    due_since(&harness, LATE).await;
    let recorder = Arc::new(Recorder::default());
    tick(&harness, &recorder).await;

    // Act
    tick(&harness, &recorder).await;

    // Assert
    assert_eq!(shown(&recorder), [announced(1)]);
}

#[tokio::test]
async fn should_announce_full_count_when_more_missed_than_one_tick_handles() {
    // Arrange
    let harness = unlocked_harness().await;
    for _ in 0..=MISSED_LIMIT {
        due_since(&harness, LATE).await;
    }
    let recorder = Arc::new(Recorder::default());
    tick(&harness, &recorder).await;

    // Act
    tick(&harness, &recorder).await;

    // Assert
    assert_eq!(
        shown(&recorder).last(),
        Some(&announced(MISSED_LIMIT.saturating_add(1)))
    );
}

#[tokio::test]
async fn should_list_missed_reminder_when_missed_while_profile_locked() {
    // Arrange
    let harness = unlocked_harness().await;
    let id = due_since(&harness, LATE).await;
    lock(&harness).await;
    tick(&harness, &Arc::new(Recorder::default())).await;
    harness
        .core
        .unlock_profile("melvyn", pin())
        .await
        .expect("profil déverrouillé");

    // Act
    let missed = missed(&harness).await;

    // Assert
    assert_eq!((missed.total, ids(&missed)), (1, vec![id]));
}

#[tokio::test]
async fn should_give_text_and_due_instant_when_reminder_missed() {
    // Arrange
    let harness = unlocked_harness().await;
    due_since(&harness, LATE).await;
    tick(&harness, &Arc::new(Recorder::default())).await;

    // Act
    let missed = missed(&harness).await;

    // Assert
    let shown = missed
        .reminders
        .first()
        .map(|reminder| (reminder.text.as_str(), reminder.due_at.as_str()));
    assert_eq!(shown, Some(("appeler Maman", "2026-12-20T09:54:00Z")));
}

#[tokio::test]
async fn should_list_missed_reminder_when_system_refused_notification() {
    // Arrange
    let harness = unlocked_harness().await;
    let id = due_since(&harness, SignedDuration::from_mins(1)).await;
    let recorder = Arc::new(Recorder::refusing());
    tick(&harness, &recorder).await;

    // Act
    let missed = missed(&harness).await;

    // Assert
    assert_eq!(ids(&missed), [id]);
}

#[tokio::test]
async fn should_give_remaining_reminders_when_shown_ones_acknowledged() {
    // Arrange
    let harness = unlocked_harness().await;
    for _ in 0..=MISSED_LIMIT {
        due_since(&harness, LATE).await;
    }
    let recorder = Arc::new(Recorder::default());
    tick(&harness, &recorder).await;
    tick(&harness, &recorder).await;
    let first = missed(&harness).await;
    let seen = first.reminders.iter().map(|reminder| reminder.id).collect();

    // Act
    let left = harness
        .core
        .acknowledge_missed_reminders("melvyn", seen)
        .await
        .expect("noté vu");

    // Assert
    assert_eq!((first.total, left.total), (21, 1));
}

#[tokio::test]
async fn should_refuse_missed_reminders_when_no_profile_unlocked() {
    // Arrange
    let harness = harness();

    // Act
    let missed = harness.core.missed_reminders().await;

    // Assert
    assert!(matches!(missed, Err(SessionError::NoActiveProfile)));
}

#[tokio::test]
async fn should_refuse_acknowledgement_when_another_profile_is_open() {
    // Arrange
    let harness = unlocked_harness().await;
    let id = due_since(&harness, LATE).await;
    tick(&harness, &Arc::new(Recorder::default())).await;

    // Act
    let refused = harness
        .core
        .acknowledge_missed_reminders("maman", vec![id.as_i64()])
        .await;

    // Assert
    assert!(matches!(refused, Err(SessionError::NoActiveProfile)));
}

#[tokio::test]
async fn should_ignore_ids_beyond_limit_when_acknowledging() {
    // Arrange
    let harness = unlocked_harness().await;
    let id = due_since(&harness, LATE).await;
    tick(&harness, &Arc::new(Recorder::default())).await;
    let mut ids = vec![0; MISSED_LIMIT as usize];
    ids.push(id.as_i64());

    // Act
    let left = harness
        .core
        .acknowledge_missed_reminders("melvyn", ids)
        .await
        .expect("noté vu");

    // Assert
    assert_eq!(left.total, 1);
}

/// Sonnerie du profil ouvert coupée pendant l'appel à Windows : le rappel est déjà marqué sonné,
/// l'index reste « en cours », puis le profil est verrouillé.
async fn interrupted(harness: &Harness) -> ReminderId {
    let id = due_since(harness, SignedDuration::from_mins(1)).await;
    let session = harness.core.active().await.expect("session ouverte");
    session
        .store
        .lock()
        .expect("verrou libre")
        .set_reminder_state(id, ReminderState::Notified, now())
        .expect("marqué sonné");
    harness
        .core
        .with_registry(|registry| {
            let alarm = registry.due_alarms(now(), 1)?.remove(0);
            Ok(registry.move_alarm(&alarm, AlarmState::Pending, AlarmState::Firing, now())?)
        })
        .await
        .expect("sonnerie en cours");
    lock(harness).await;
    id
}

#[tokio::test]
async fn should_list_reminder_when_ringing_was_interrupted() {
    // Arrange
    let harness = unlocked_harness().await;
    let id = interrupted(&harness).await;
    harness
        .core
        .unlock_profile("melvyn", pin())
        .await
        .expect("profil déverrouillé");

    // Act
    let missed = missed(&harness).await;

    // Assert
    assert_eq!(ids(&missed), [id]);
}

#[tokio::test]
async fn should_announce_missed_reminder_when_ringing_was_interrupted() {
    // Arrange
    let harness = unlocked_harness().await;
    interrupted(&harness).await;
    let recorder = Arc::new(Recorder::default());
    let notifier: Arc<dyn Notifier> = Arc::clone(&recorder) as Arc<dyn Notifier>;

    // Act
    harness
        .core
        .announce_interrupted(&notifier)
        .await
        .expect("sonneries reprises");

    // Assert
    assert_eq!(shown(&recorder), [announced(1)]);
}

#[tokio::test]
async fn should_announce_each_profile_when_two_missed_reminders() {
    // Arrange
    let harness = unlocked_harness().await;
    due_since(&harness, LATE).await;
    harness
        .core
        .create_profile("maman", "Maman", None)
        .await
        .expect("profil créé");
    harness
        .core
        .unlock_profile("maman", None)
        .await
        .expect("profil déverrouillé");
    due_since(&harness, LATE).await;
    let recorder = Arc::new(Recorder::default());

    // Act
    tick(&harness, &recorder).await;

    // Assert
    let maman = Notice::Missed {
        name: "Maman".to_owned(),
        count: 1,
    };
    let shown = shown(&recorder);
    assert_eq!(
        (
            shown.len(),
            shown.contains(&maman),
            shown.contains(&announced(1))
        ),
        (2, true, true)
    );
}
