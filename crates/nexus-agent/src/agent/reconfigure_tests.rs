//! Tests du changement de configuration : résumé complet avec l'ancienne, puis la nouvelle.

use std::sync::Mutex;

use anthropic::ErrorType;
use anthropic::transport::mock::MockHttpClient;
use anthropic::types::beta::messages::BetaMessageParam;
use nexus_storage::{Configuration, ProfileStore};

use nexus_core::MicroUsd;
use tokio::sync::mpsc::unbounded_channel;
use tokio_util::sync::CancellationToken;

use super::test_helpers::{send, sent_json, sent_messages, stored_roles};
use crate::compaction::summary;
use crate::date_message::date_message;
use crate::error::AgentError;
use crate::events::TurnOutcome;
use crate::history::encode;
use crate::test_support::{
    compaction_reply, mock_agent, now, reply, settings, settings_with_budget,
};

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

/// Ouvre une conversation sous une ancienne configuration, réduite à un résumé complet.
fn summarized_old_conversation(store: &Mutex<ProfileStore>) {
    old_conversation(store, 0);
    let mut store = store.lock().expect("verrou libre");
    let conversation = store
        .current_conversation()
        .expect("conversation lue")
        .expect("conversation ouverte");
    let summary = summary(&compaction_reply("Résumé"), None)
        .expect("résumé lu")
        .expect("résumé présent");
    store
        .append_compaction(conversation, &summary, now())
        .expect("résumé ajouté");
}

#[tokio::test]
async fn should_change_configuration_without_summary_request_when_context_is_only_a_summary() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(reply("Bonjour", "end_turn"));
    let (mut agent, store) = mock_agent(&mock);
    summarized_old_conversation(&store);

    // Act
    send(&mut agent, "Salut").await.expect("tour mené");

    // Assert
    assert_eq!(mock.requests().len(), 1);
    assert_ne!(sent_json(&mock, 0)["system"], OLD_SYSTEM);
}

#[tokio::test]
async fn should_not_store_message_when_cancelled_during_reconfiguration() {
    // Arrange
    let mock = MockHttpClient::new();
    let (mut agent, store) = mock_agent(&mock);
    old_conversation(&store, 1);
    let cancel = CancellationToken::new();
    cancel.cancel();
    let (sender, _receiver) = unbounded_channel();

    // Act
    let outcome = agent
        .send("Tu es là ?", &settings(), &sender, &cancel)
        .await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Cancelled)));
    assert_eq!(stored_roles(&store).len(), 3);
}

#[tokio::test]
async fn should_stop_turn_when_summary_exhausts_budget() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(compaction_reply("Résumé"));
    let (mut agent, store) = mock_agent(&mock);
    old_conversation(&store, 1);
    let (sender, _receiver) = unbounded_channel();
    let budget = settings_with_budget(MicroUsd::from_micros(500_000));

    // Act
    let outcome = agent
        .send("Tu es là ?", &budget, &sender, &CancellationToken::new())
        .await;

    // Assert
    assert!(matches!(outcome, Err(AgentError::BudgetExhausted)));
}

#[tokio::test]
async fn should_restart_with_new_configuration_when_reconfiguration_failed_three_times() {
    // Arrange
    let mock = MockHttpClient::new();
    for _ in 0..3 {
        mock.push_api_error(500, ErrorType::Api, "panne");
        mock.push_message_stream(reply("Re-bonjour", "end_turn"));
    }
    let (mut agent, store) = mock_agent(&mock);
    old_conversation(&store, 1);
    for _ in 0..2 {
        send(&mut agent, "Tu es là ?").await.expect("tour mené");
    }

    // Act
    send(&mut agent, "Toujours là ?")
        .await
        .expect("troisième tour");

    // Assert
    let request = sent_json(&mock, 5);
    assert_ne!(request["system"], OLD_SYSTEM);
    assert_eq!(request["messages"].as_array().map(Vec::len), Some(2));
}
