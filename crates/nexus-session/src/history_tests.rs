//! Tests de l'historique montré au déverrouillage.

use std::sync::Arc;

use serde_json::json;
use tokio::sync::mpsc::unbounded_channel;

use crate::broker::EventSink;
use crate::ipc::TurnEventDto;

use crate::error::SessionError;
use crate::test_support::{harness, recording_sink, reply, unlocked_harness};

#[tokio::test]
async fn should_refuse_history_when_no_profile_unlocked() {
    // Arrange
    let harness = harness();

    // Act
    let history = harness.core.conversation_history().await;

    // Assert
    assert!(matches!(history, Err(SessionError::NoActiveProfile)));
}

#[tokio::test]
async fn should_return_empty_history_when_no_conversation_yet() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let history = harness
        .core
        .conversation_history()
        .await
        .expect("historique lu");

    // Assert
    assert!(history.is_empty());
}

#[tokio::test]
async fn should_return_exchange_when_a_turn_has_ended() {
    // Arrange
    let harness = unlocked_harness().await;
    harness.mock.push_message_stream(reply("Salut Melvyn !"));
    let (sink, _received) = recording_sink();
    harness
        .core
        .send_message("Bonjour", sink)
        .await
        .expect("tour terminé");

    // Act
    let history = harness
        .core
        .conversation_history()
        .await
        .expect("historique lu");

    // Assert
    let shown: Vec<_> = history
        .iter()
        .map(|entry| json!({ "role": entry.role, "text": entry.text }))
        .collect();
    assert_eq!(
        shown,
        [
            json!({ "role": "user", "text": "Bonjour" }),
            json!({ "role": "assistant", "text": "Salut Melvyn !" }),
        ]
    );
}

#[tokio::test]
async fn should_serialize_entry_in_camel_case_when_sent_to_interface() {
    // Arrange
    let harness = unlocked_harness().await;
    harness.mock.push_message_stream(reply("Salut !"));
    let (sink, _received) = recording_sink();
    harness
        .core
        .send_message("Bonjour", sink)
        .await
        .expect("tour terminé");
    let history = harness
        .core
        .conversation_history()
        .await
        .expect("historique lu");

    // Act
    let json = serde_json::to_value(&history[0]).expect("entrée sérialisée");

    // Assert
    assert_eq!(
        json,
        json!({
            "seq": 0, "role": "user", "at": "2026-12-20T10:00:00Z", "text": "Bonjour",
            "truncated": false
        })
    );
}

#[tokio::test]
async fn should_show_only_texts_when_turn_used_a_tool() {
    // Arrange
    let harness = unlocked_harness().await;
    harness
        .mock
        .push_message_stream(crate::test_support::remember_call("Maman aime le thé"));
    harness.mock.push_message_stream(reply("C'est noté."));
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
    });
    harness
        .core
        .send_message("Retiens que Maman aime le thé", sink)
        .await
        .expect("tour terminé");

    // Act
    let history = harness
        .core
        .conversation_history()
        .await
        .expect("historique lu");

    // Assert
    let texts: Vec<&str> = history.iter().map(|entry| entry.text.as_str()).collect();
    assert_eq!(texts, ["Retiens que Maman aime le thé", "C'est noté."]);
}

#[tokio::test]
async fn should_refuse_history_when_profile_locked_after_unlock() {
    // Arrange
    let harness = unlocked_harness().await;
    harness
        .core
        .lock_profile()
        .await
        .expect("profil verrouillé");

    // Act
    let history = harness.core.conversation_history().await;

    // Assert
    assert!(matches!(history, Err(SessionError::NoActiveProfile)));
}
