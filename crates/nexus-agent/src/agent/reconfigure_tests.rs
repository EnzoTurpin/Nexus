//! Tests du changement de configuration : résumé complet avec l'ancienne, puis la nouvelle.

use std::sync::Mutex;

use anthropic::ErrorType;
use anthropic::transport::mock::MockHttpClient;
use anthropic::types::beta::messages::BetaMessageParam;
use nexus_storage::{Configuration, ProfileStore};

use super::test_helpers::{send, sent_json, sent_messages};
use crate::date_message::date_message;
use crate::events::TurnOutcome;
use crate::history::encode;
use crate::test_support::{compaction_reply, mock_agent, now, reply};

const OLD_SYSTEM: &str = "Ancienne consigne";

/// Ouvre une conversation sous une ancienne configuration, avec `turns` tours déjà menés.
fn old_conversation(store: &Mutex<ProfileStore>, turns: usize) {
    let configuration = Configuration {
        system: serde_json::Value::String(OLD_SYSTEM.to_owned()).to_string(),
        tools: "[]".to_owned(),
    };
    let mut store = store.lock().expect("verrou libre");
    let conversation = store
        .open_conversation(&configuration, now())
        .expect("conversation ouverte");
    for _ in 0..turns {
        let assistant: BetaMessageParam =
            serde_json::from_value(serde_json::json!({ "role": "assistant", "content": "Salut" }))
                .expect("message valide");
        for message in [
            BetaMessageParam::user("Bonjour"),
            date_message(now()),
            assistant,
        ] {
            let message = encode(&message).expect("encodé");
            store
                .append_message(conversation, &message, now())
                .expect("message ajouté");
        }
    }
}

#[tokio::test]
async fn should_summarize_with_old_configuration_when_configuration_changed() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(compaction_reply("Résumé"));
    mock.push_message_stream(reply("Re-bonjour", "end_turn"));
    let (mut agent, store) = mock_agent(&mock);
    old_conversation(&store, 1);

    // Act
    send(&mut agent, "Tu es là ?").await.expect("tour mené");

    // Assert
    let compaction = sent_json(&mock, 0);
    assert_eq!(compaction["system"], OLD_SYSTEM);
    assert_eq!(compaction["compaction"]["type"], "summarize");
}

#[tokio::test]
async fn should_send_new_configuration_after_summary_when_configuration_changed() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(compaction_reply("Résumé"));
    mock.push_message_stream(reply("Re-bonjour", "end_turn"));
    let (mut agent, store) = mock_agent(&mock);
    old_conversation(&store, 1);

    // Act
    send(&mut agent, "Tu es là ?").await.expect("tour mené");

    // Assert
    assert_ne!(sent_json(&mock, 1)["system"], OLD_SYSTEM);
    let messages = sent_messages(&mock, 1);
    assert_eq!(messages[0]["content"][0]["type"], "compaction");
    assert_eq!(messages.len(), 3);
}

#[tokio::test]
async fn should_replace_empty_conversation_when_configuration_changed() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(reply("Bonjour", "end_turn"));
    let (mut agent, store) = mock_agent(&mock);
    old_conversation(&store, 0);

    // Act
    send(&mut agent, "Salut").await.expect("tour mené");

    // Assert
    assert_eq!(mock.requests().len(), 1);
    assert_ne!(sent_json(&mock, 0)["system"], OLD_SYSTEM);
}

#[tokio::test]
async fn should_keep_old_configuration_when_summary_fails() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_api_error(500, ErrorType::Api, "panne");
    mock.push_message_stream(reply("Re-bonjour", "end_turn"));
    let (mut agent, store) = mock_agent(&mock);
    old_conversation(&store, 1);

    // Act
    let outcome = send(&mut agent, "Tu es là ?").await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Completed)));
    assert_eq!(sent_json(&mock, 1)["system"], OLD_SYSTEM);
}

#[tokio::test]
async fn should_retry_reconfiguration_when_previous_attempt_failed() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_api_error(500, ErrorType::Api, "panne");
    mock.push_message_stream(reply("Re-bonjour", "end_turn"));
    mock.push_message_stream(compaction_reply("Résumé"));
    mock.push_message_stream(reply("Oui", "end_turn"));
    let (mut agent, store) = mock_agent(&mock);
    old_conversation(&store, 1);
    send(&mut agent, "Tu es là ?").await.expect("premier tour");

    // Act
    send(&mut agent, "Toujours là ?")
        .await
        .expect("second tour");

    // Assert
    assert_eq!(sent_json(&mock, 2)["compaction"]["type"], "summarize");
    assert_ne!(sent_json(&mock, 3)["system"], OLD_SYSTEM);
}
