//! Tests des tours : envoi, relais des événements, confirmations et annulation.

use std::sync::Arc;

use serde_json::{Value, json};
use tokio::sync::mpsc::unbounded_channel;

use crate::broker::EventSink;
use crate::error::SessionError;
use crate::ipc::{TurnEventDto, TurnOutcomeDto};
use crate::test_support::{harness, recording_sink, remember_call, reply, unlocked_harness};
use crate::turn::MAX_MESSAGE_CHARS;

#[tokio::test]
async fn should_refuse_message_when_no_profile_unlocked() {
    // Arrange
    let harness = harness();
    let (sink, _received) = recording_sink();

    // Act
    let sent = harness.core.send_message("Bonjour", sink).await;

    // Assert
    assert!(matches!(sent, Err(SessionError::NoActiveProfile)));
}

#[tokio::test]
async fn should_refuse_message_when_too_long() {
    // Arrange
    let harness = unlocked_harness().await;
    let (sink, _received) = recording_sink();
    let text = "a".repeat(MAX_MESSAGE_CHARS + 1);

    // Act
    let sent = harness.core.send_message(&text, sink).await;

    // Assert
    assert!(matches!(sent, Err(SessionError::MessageTooLong)));
    assert!(harness.mock.requests().is_empty());
}

#[tokio::test]
async fn should_refuse_message_when_api_key_missing() {
    // Arrange
    let harness = harness();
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
    let (sink, _received) = recording_sink();

    // Act
    let sent = harness.core.send_message("Bonjour", sink).await;

    // Assert
    assert!(matches!(sent, Err(SessionError::ApiKeyMissing)));
}

#[tokio::test]
async fn should_relay_reply_text_when_turn_completes() {
    // Arrange
    let harness = unlocked_harness().await;
    harness.mock.push_message_stream(reply("Bonjour Melvyn"));
    let (sink, received) = recording_sink();

    // Act
    let outcome = harness.core.send_message("Bonjour", sink).await;

    // Assert
    assert_eq!(outcome.expect("tour terminé"), TurnOutcomeDto::Completed);
    let text: String = received
        .lock()
        .expect("verrou libre")
        .iter()
        .filter(|event| event["kind"] == "textDelta")
        .filter_map(|event| event["text"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(text, "Bonjour Melvyn");
}

#[tokio::test]
async fn should_refuse_second_turn_when_one_is_running() {
    // Arrange
    let harness = unlocked_harness().await;
    let session = harness.core.active().await.expect("session");
    let _running = session.agent.lock().await;
    let (sink, _received) = recording_sink();

    // Act
    let sent = harness.core.send_message("Bonjour", sink).await;

    // Assert
    assert!(matches!(sent, Err(SessionError::TurnInProgress)));
}

/// Destinataire qui répond `approved` à chaque demande de confirmation, comme l'interface.
fn answering_sink(harness: &crate::test_support::Harness, approved: bool) -> EventSink {
    let (requests, mut pending) = unbounded_channel::<u32>();
    let core = Arc::clone(&harness.core);
    tokio::spawn(async move {
        while let Some(id) = pending.recv().await {
            core.answer_confirmation(id, approved)
                .await
                .expect("réponse transmise");
        }
    });
    Arc::new(move |event: TurnEventDto| {
        if let TurnEventDto::ConfirmationRequested { id, .. } = event {
            requests.send(id).expect("répondeur actif");
        }
    })
}

#[tokio::test]
async fn should_run_tool_when_user_approves_confirmation() {
    // Arrange
    let harness = unlocked_harness().await;
    harness
        .mock
        .push_message_stream(remember_call("Maman aime le thé"));
    harness.mock.push_message_stream(reply("C'est noté."));
    let sink = answering_sink(&harness, true);

    // Act
    let outcome = harness.core.send_message("Retiens ça", sink).await;

    // Assert
    assert_eq!(outcome.expect("tour terminé"), TurnOutcomeDto::Completed);
    let results = &harness.mock.requests()[1].json()["messages"];
    let last = results.as_array().and_then(|messages| messages.last());
    assert_eq!(last.expect("résultat")["content"][0].get("is_error"), None);
}

#[tokio::test]
async fn should_send_error_result_when_user_rejects_confirmation() {
    // Arrange
    let harness = unlocked_harness().await;
    harness
        .mock
        .push_message_stream(remember_call("Maman aime le thé"));
    harness.mock.push_message_stream(reply("D'accord."));
    let sink = answering_sink(&harness, false);

    // Act
    harness
        .core
        .send_message("Retiens ça", sink)
        .await
        .expect("tour terminé");

    // Assert
    let results = &harness.mock.requests()[1].json()["messages"];
    let last = results.as_array().and_then(|messages| messages.last());
    assert_eq!(last.expect("résultat")["content"][0]["is_error"], true);
}

#[tokio::test(start_paused = true)]
async fn should_reject_and_announce_expiry_when_nobody_answers() {
    // Arrange
    let harness = unlocked_harness().await;
    harness
        .mock
        .push_message_stream(remember_call("Maman aime le thé"));
    harness.mock.push_message_stream(reply("D'accord."));
    let (sink, received) = recording_sink();

    // Act
    harness
        .core
        .send_message("Retiens ça", sink)
        .await
        .expect("tour terminé");

    // Assert
    let kinds: Vec<Value> = received
        .lock()
        .expect("verrou libre")
        .iter()
        .filter(|event| event["kind"] == "confirmationClosed")
        .cloned()
        .collect();
    assert_eq!(
        kinds,
        [json!({ "kind": "confirmationClosed", "id": 1, "reason": "expired" })]
    );
}

#[tokio::test]
async fn should_refuse_answer_when_confirmation_unknown() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let answered = harness.core.answer_confirmation(42, true).await;

    // Assert
    assert!(matches!(answered, Err(SessionError::ConfirmationUnknown)));
}

#[tokio::test]
async fn should_report_no_turn_when_cancelled_while_idle() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let cancelled = harness.core.emergency_stop().await;

    // Assert
    assert!(!cancelled.expect("arrêt traité"));
}

#[tokio::test]
async fn should_stop_turn_when_emergency_stop_during_confirmation() {
    // Arrange
    let harness = unlocked_harness().await;
    harness
        .mock
        .push_message_stream(remember_call("Maman aime le thé"));
    let core = Arc::clone(&harness.core);
    let (stops, mut stop_requests) = unbounded_channel::<()>();
    tokio::spawn(async move {
        if stop_requests.recv().await.is_some() {
            core.emergency_stop().await.expect("arrêt traité");
        }
    });
    let sink: EventSink = Arc::new(move |event: TurnEventDto| {
        if matches!(event, TurnEventDto::ConfirmationRequested { .. }) {
            stops.send(()).expect("arrêt envoyé");
        }
    });

    // Act
    let outcome = harness.core.send_message("Retiens ça", sink).await;

    // Assert
    assert_eq!(outcome.expect("tour annulé"), TurnOutcomeDto::Cancelled);
}

#[tokio::test]
async fn should_start_fresh_conversation_when_asked() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let started = harness.core.new_conversation().await;

    // Assert
    assert!(started.is_ok());
}

#[tokio::test]
async fn should_cancel_turn_when_profile_locked_during_confirmation() {
    // Arrange
    let harness = unlocked_harness().await;
    harness
        .mock
        .push_message_stream(remember_call("Maman aime le thé"));
    let core = Arc::clone(&harness.core);
    let (locks, mut lock_requests) = unbounded_channel::<()>();
    let locking = tokio::spawn(async move {
        if lock_requests.recv().await.is_some() {
            core.lock_profile().await.expect("profil verrouillé");
        }
    });
    let sink: EventSink = Arc::new(move |event: TurnEventDto| {
        if matches!(event, TurnEventDto::ConfirmationRequested { .. }) {
            locks.send(()).expect("verrouillage demandé");
        }
    });

    // Act
    let outcome = harness.core.send_message("Retiens ça", sink).await;

    // Assert
    assert_eq!(outcome.expect("tour annulé"), TurnOutcomeDto::Cancelled);
    locking.await.expect("verrouillage terminé");
    assert!(harness.core.active_profile().await.expect("lu").is_none());
}

#[tokio::test]
async fn should_relay_events_in_order_when_user_approves() {
    // Arrange
    let harness = unlocked_harness().await;
    harness
        .mock
        .push_message_stream(remember_call("Maman aime le thé"));
    harness.mock.push_message_stream(reply("C'est noté."));
    let (recording, received) = recording_sink();
    let (requests, mut pending) = unbounded_channel::<u32>();
    let core = Arc::clone(&harness.core);
    tokio::spawn(async move {
        while let Some(id) = pending.recv().await {
            core.answer_confirmation(id, true)
                .await
                .expect("réponse transmise");
        }
    });
    let sink: EventSink = Arc::new(move |event: TurnEventDto| {
        if let TurnEventDto::ConfirmationRequested { id, .. } = &event {
            requests.send(*id).expect("répondeur actif");
        }
        recording(event);
    });

    // Act
    harness
        .core
        .send_message("Retiens ça", sink)
        .await
        .expect("tour terminé");

    // Assert
    let kinds: Vec<String> = received
        .lock()
        .expect("verrou libre")
        .iter()
        .filter_map(|event| event["kind"].as_str().map(str::to_owned))
        .filter(|kind| kind != "textDelta")
        .collect();
    assert_eq!(
        kinds,
        [
            "messageStored",
            "confirmationRequested",
            "confirmationClosed",
            "toolCall"
        ]
    );
}
