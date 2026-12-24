//! Tests des routines : saisie, échéances, exécution unique.

use std::sync::{Arc, Mutex};

use jiff::{SignedDuration, Timestamp};
use nexus_core::Clock;
use secrecy::SecretString;

use crate::error::SessionError;
use crate::ipc::{PendingRoutine, RoutineInput, TurnOutcomeDto};
use crate::test_support::{Harness, pin, recording_sink, reply, unlocked_harness_at};

/// Horloge que le test avance.
struct MovingClock(Mutex<Timestamp>);

impl Clock for MovingClock {
    fn now(&self) -> Timestamp {
        *self.0.lock().expect("horloge")
    }
}

/// 8 h à Paris, un jeudi.
fn eight() -> Timestamp {
    "2026-12-24T07:00:00Z".parse().expect("instant valide")
}

fn morning() -> RoutineInput {
    RoutineInput {
        text: "Résume ma journée".to_owned(),
        days: 127,
        minute: 8 * 60,
        cap_micros: 150_000,
    }
}

/// Profil ouvert avec la routine de 8 h, créée une heure plus tôt ; l'heure est ensuite `later` après
/// l'échéance.
async fn with_routine(later: SignedDuration) -> (Harness, i64) {
    let clock = Arc::new(MovingClock(Mutex::new(
        eight() - SignedDuration::from_hours(1),
    )));
    let harness = unlocked_harness_at(clock.clone()).await;
    let routines = harness.core.add_routine(pin(), morning()).await;
    let id = routines.expect("routine ajoutée")[0].id;
    *clock.0.lock().expect("horloge") = eight() + later;
    (harness, id)
}

async fn pending(harness: &Harness) -> Option<PendingRoutine> {
    harness.core.routines().await.expect("routines lues")[0].pending
}

#[tokio::test]
async fn should_be_due_when_time_has_just_come() {
    // Arrange
    let (harness, _id) = with_routine(SignedDuration::from_secs(20)).await;

    // Act
    let pending = pending(&harness).await;

    // Assert
    assert_eq!(pending, Some(PendingRoutine::Due));
}

#[tokio::test]
async fn should_be_missed_when_nexus_comes_back_later() {
    // Arrange
    let (harness, _id) = with_routine(SignedDuration::from_mins(30)).await;

    // Act
    let pending = pending(&harness).await;

    // Assert
    assert_eq!(pending, Some(PendingRoutine::Missed));
}

#[tokio::test]
async fn should_run_once_when_asked_twice() {
    // Arrange
    let (harness, id) = with_routine(SignedDuration::ZERO).await;
    harness.mock.push_message_stream(reply("Rien de prévu."));
    let first = harness.core.run_routine(id, recording_sink().0).await;

    // Act
    let second = harness.core.run_routine(id, recording_sink().0).await;

    // Assert
    assert_eq!(first.expect("exécutée"), TurnOutcomeDto::Completed);
    assert!(matches!(second, Err(SessionError::RoutineNotDue)));
    assert_eq!(harness.mock.requests().len(), 1);
}

#[tokio::test]
async fn should_show_reply_in_history_when_routine_has_run() {
    // Arrange
    let (harness, id) = with_routine(SignedDuration::ZERO).await;
    harness.mock.push_message_stream(reply("Rien de prévu."));

    // Act
    harness
        .core
        .run_routine(id, recording_sink().0)
        .await
        .expect("exécutée");

    // Assert
    let history = harness.core.conversation_history().await;
    let texts: Vec<String> = history
        .expect("historique lu")
        .into_iter()
        .map(|entry| entry.text)
        .collect();
    assert_eq!(texts, ["Routine : Résume ma journée", "Rien de prévu."]);
}

#[tokio::test]
async fn should_have_nothing_pending_when_missed_routine_is_dismissed() {
    // Arrange
    let (harness, id) = with_routine(SignedDuration::from_hours(2)).await;

    // Act
    let routines = harness.core.dismiss_routines(vec![id]).await;

    // Assert
    assert_eq!(routines.expect("écartée")[0].pending, None);
    assert!(harness.mock.requests().is_empty());
}

#[tokio::test]
async fn should_refuse_routine_when_pin_is_wrong() {
    // Arrange
    let (harness, _id) = with_routine(SignedDuration::ZERO).await;
    let wrong = Some(SecretString::from("0000"));

    // Act
    let added = harness.core.add_routine(wrong, morning()).await;

    // Assert
    assert!(matches!(added, Err(SessionError::PinRejected)));
}

#[tokio::test]
async fn should_refuse_routine_when_cap_is_too_high() {
    // Arrange
    let (harness, _id) = with_routine(SignedDuration::ZERO).await;
    let costly = RoutineInput {
        cap_micros: 5_000_000,
        ..morning()
    };

    // Act
    let added = harness.core.add_routine(pin(), costly).await;

    // Assert
    assert!(matches!(added, Err(SessionError::InvalidRoutine)));
}
