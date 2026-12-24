//! Tests de la boucle d'outils : un tour complet contre le faux serveur de l'API.

use std::sync::Arc;

use anthropic::transport::mock::MockHttpClient;
use nexus_core::{Autonomy, CapabilitySet, MicroUsd};
use nexus_storage::Role;
use serde_json::json;
use tokio::sync::mpsc::unbounded_channel;
use tokio_util::sync::CancellationToken;

use super::limits::MAX_TOOL_ITERATIONS;
use super::test_helpers::{
    approving, calling, memory_count, remember_call, send_with, sent_json, sent_results,
    stored_roles, tool_agent,
};
use crate::confirmation::ConfirmationAnswer;
use crate::error::AgentError;
use crate::events::{TurnEvent, TurnOutcome};
use crate::settings::TurnSettings;
use crate::test_support::{FakeConfirmer, reply, settings, settings_with_budget};

#[tokio::test]
async fn should_store_memory_and_return_result_when_user_approves() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(remember_call("Maman aime le thé"));
    mock.push_message_stream(reply("C'est noté.", "end_turn"));
    let confirmer = approving();
    let (mut agent, store) = tool_agent(&mock, confirmer.clone());

    // Act
    let outcome = send_with(&mut agent, &settings()).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Completed)));
    let results = sent_results(&mock, 1);
    assert_eq!(results[0]["tool_use_id"], "toolu_1");
    assert!(results[0].get("is_error").is_none());
    assert_eq!(memory_count(&store), 1);
    assert_eq!(confirmer.requests()[0].tool, "remember");
}

#[tokio::test]
async fn should_not_ask_confirmation_when_autonomy_free_and_action_reversible() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(remember_call("Maman aime le thé"));
    mock.push_message_stream(reply("C'est noté.", "end_turn"));
    let confirmer = Arc::new(FakeConfirmer::answering(ConfirmationAnswer::Rejected));
    let (mut agent, store) = tool_agent(&mock, confirmer.clone());
    let free = TurnSettings {
        autonomy: Autonomy::Free,
        ..settings()
    };

    // Act
    let outcome = send_with(&mut agent, &free).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Completed)));
    assert!(confirmer.requests().is_empty());
    assert_eq!(memory_count(&store), 1);
}

#[tokio::test]
async fn should_send_rejection_to_claude_when_user_rejects() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(remember_call("Maman aime le thé"));
    mock.push_message_stream(reply("D'accord.", "end_turn"));
    let confirmer = Arc::new(FakeConfirmer::answering(ConfirmationAnswer::Rejected));
    let (mut agent, store) = tool_agent(&mock, confirmer);

    // Act
    let outcome = send_with(&mut agent, &settings()).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Completed)));
    let results = sent_results(&mock, 1);
    assert_eq!(results[0]["is_error"], true);
    assert!(results[0]["content"].to_string().contains("refusé"));
    assert_eq!(memory_count(&store), 0);
}

#[tokio::test]
async fn should_deny_call_without_asking_when_capability_not_consented() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(remember_call("Maman aime le thé"));
    mock.push_message_stream(reply("Je ne peux pas.", "end_turn"));
    let confirmer = approving();
    let (mut agent, store) = tool_agent(&mock, confirmer.clone());
    let no_memory = TurnSettings {
        capabilities: CapabilitySet::empty(),
        ..settings()
    };

    // Act
    let outcome = send_with(&mut agent, &no_memory).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Completed)));
    let results = sent_results(&mock, 1);
    assert_eq!(results[0]["is_error"], true);
    assert!(results[0]["content"].to_string().contains("réglages"));
    assert!(confirmer.requests().is_empty());
    assert_eq!(memory_count(&store), 0);
}

#[tokio::test]
async fn should_return_error_result_when_tool_unknown() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(calling(
        &[("toolu_1", "format_disk", json!({}))],
        "tool_use",
    ));
    mock.push_message_stream(reply("Pardon.", "end_turn"));
    let (mut agent, _store) = tool_agent(&mock, approving());

    // Act
    let outcome = send_with(&mut agent, &settings()).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Completed)));
    assert_eq!(sent_results(&mock, 1)[0]["is_error"], true);
}

#[tokio::test]
async fn should_return_error_result_without_asking_when_input_invalid() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(remember_call("   "));
    mock.push_message_stream(reply("Pardon.", "end_turn"));
    let confirmer = approving();
    let (mut agent, _store) = tool_agent(&mock, confirmer.clone());

    // Act
    let outcome = send_with(&mut agent, &settings()).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Completed)));
    assert_eq!(sent_results(&mock, 1)[0]["is_error"], true);
    assert!(confirmer.requests().is_empty());
}

#[tokio::test]
async fn should_not_ask_confirmation_when_memory_to_update_is_missing() {
    // Arrange
    let mock = MockHttpClient::new();
    let input = json!({ "id": 99, "content": "texte" });
    mock.push_message_stream(calling(&[("toolu_1", "update_memory", input)], "tool_use"));
    mock.push_message_stream(reply("Introuvable.", "end_turn"));
    let confirmer = approving();
    let (mut agent, _store) = tool_agent(&mock, confirmer.clone());

    // Act
    let outcome = send_with(&mut agent, &settings()).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Completed)));
    assert_eq!(sent_results(&mock, 1)[0]["is_error"], true);
    assert!(confirmer.requests().is_empty());
}

#[tokio::test]
async fn should_stop_turn_when_tool_iterations_reach_limit() {
    // Arrange
    let mock = MockHttpClient::new();
    for _ in 0..=MAX_TOOL_ITERATIONS {
        let input = json!({ "query": "thé" });
        mock.push_message_stream(calling(
            &[("toolu_1", "search_memories", input)],
            "tool_use",
        ));
    }
    let (mut agent, store) = tool_agent(&mock, approving());

    // Act
    let outcome = send_with(&mut agent, &settings()).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::ToolLimitReached)));
    assert_eq!(mock.requests().len(), MAX_TOOL_ITERATIONS + 1);
    assert_eq!(stored_roles(&store).last(), Some(&Role::User));
}

#[tokio::test]
async fn should_answer_cut_calls_with_error_when_reply_truncated() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(calling(
        &[("toolu_1", "remember", json!({ "content": "thé" }))],
        "max_tokens",
    ));
    let confirmer = approving();
    let (mut agent, store) = tool_agent(&mock, confirmer.clone());

    // Act
    let outcome = send_with(&mut agent, &settings()).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Truncated)));
    assert_eq!(stored_roles(&store).last(), Some(&Role::User));
    assert!(confirmer.requests().is_empty());
}

#[tokio::test]
async fn should_stop_turn_when_budget_exhausted_between_tool_iterations() {
    // Arrange
    let mock = MockHttpClient::new();
    let input = json!({ "query": "thé" });
    mock.push_message_stream(calling(
        &[("toolu_1", "search_memories", input)],
        "tool_use",
    ));
    let (mut agent, store) = tool_agent(&mock, approving());
    let budget = settings_with_budget(MicroUsd::from_micros(5_000));

    // Act
    let outcome = send_with(&mut agent, &budget).await;

    // Assert
    assert!(matches!(outcome, Err(AgentError::BudgetExhausted)));
    assert_eq!(mock.requests().len(), 1);
    assert_eq!(stored_roles(&store).last(), Some(&Role::User));
}

#[tokio::test]
async fn should_emit_tool_call_event_when_tool_executes() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(remember_call("Maman aime le thé"));
    mock.push_message_stream(reply("C'est noté.", "end_turn"));
    let (mut agent, _store) = tool_agent(&mock, approving());
    let (sender, mut receiver) = unbounded_channel();

    // Act
    agent
        .send("Retiens ça", &sender, &CancellationToken::new())
        .await
        .expect("tour terminé");

    // Assert
    let events = std::iter::from_fn(|| receiver.try_recv().ok());
    assert!(
        events
            .into_iter()
            .any(|event| event == TurnEvent::ToolCall("remember"))
    );
}

/// Événements d'un tour qui appelle `calls`, approuvés, puis répond.
async fn events_of(calls: &[(&str, &str, serde_json::Value)]) -> Vec<TurnEvent> {
    let mock = MockHttpClient::new();
    mock.push_message_stream(calling(calls, "tool_use"));
    mock.push_message_stream(reply("C'est fait.", "end_turn"));
    let (mut agent, _store) = tool_agent(&mock, approving());
    let (sender, mut receiver) = unbounded_channel();
    agent
        .send("Rappelle-moi", &sender, &CancellationToken::new())
        .await
        .expect("tour terminé");
    std::iter::from_fn(|| receiver.try_recv().ok()).collect()
}

#[tokio::test]
async fn should_signal_alarm_change_when_reminder_set() {
    // Arrange
    let call = (
        "toolu_1",
        "set_reminder",
        json!({ "text": "thé", "at": "2027-01-10T09:00" }),
    );

    // Act
    let events = events_of(&[call]).await;

    // Assert
    assert!(events.contains(&TurnEvent::AlarmsChanged));
}

#[tokio::test]
async fn should_not_signal_alarm_change_when_reminder_refused() {
    // Arrange
    let call = (
        "toolu_1",
        "set_reminder",
        json!({ "text": "thé", "at": "2020-01-10T09:00" }),
    );

    // Act
    let events = events_of(&[call]).await;

    // Assert
    assert!(!events.contains(&TurnEvent::AlarmsChanged));
}

#[tokio::test]
async fn should_send_standard_tools_when_conversation_opened() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(reply("Bonjour !", "end_turn"));
    let (mut agent, _store) = tool_agent(&mock, approving());

    // Act
    send_with(&mut agent, &settings())
        .await
        .expect("tour terminé");

    // Assert
    let tools = sent_json(&mock, 0)["tools"]
        .as_array()
        .expect("outils")
        .len();
    assert_eq!(tools, 31);
}

/// Réponse qui appelle `remember` `count` fois, avec des identifiants distincts.
fn remembering(count: usize) -> anthropic::types::beta::messages::BetaMessage {
    let ids: Vec<String> = (1..=count).map(|index| format!("toolu_{index}")).collect();
    let calls: Vec<(&str, &str, serde_json::Value)> = ids
        .iter()
        .enumerate()
        .map(|(index, id)| {
            (
                id.as_str(),
                "remember",
                json!({ "content": format!("fait {index}") }),
            )
        })
        .collect();
    calling(&calls, "tool_use")
}

fn free() -> TurnSettings {
    TurnSettings {
        autonomy: Autonomy::Free,
        ..settings()
    }
}

#[tokio::test]
async fn should_refuse_fourth_remember_when_three_executed_in_turn() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(remembering(4));
    mock.push_message_stream(reply("C'est noté.", "end_turn"));
    let (mut agent, store) = tool_agent(&mock, approving());

    // Act
    send_with(&mut agent, &free()).await.expect("tour terminé");

    // Assert
    let errors: Vec<bool> = sent_results(&mock, 1)
        .iter()
        .map(|result| result.get("is_error").is_some())
        .collect();
    assert_eq!(errors, [false, false, false, true]);
    let stored = store
        .lock()
        .expect("verrou libre")
        .search_memories("fait", 10);
    assert_eq!(stored.expect("recherche").len(), 3);
}

#[tokio::test]
async fn should_reset_remember_count_when_new_turn_starts() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(remembering(3));
    mock.push_message_stream(reply("C'est noté.", "end_turn"));
    mock.push_message_stream(remember_call("Melvyn aime le foot"));
    mock.push_message_stream(reply("C'est noté.", "end_turn"));
    let (mut agent, _store) = tool_agent(&mock, approving());
    send_with(&mut agent, &free()).await.expect("premier tour");

    // Act
    send_with(&mut agent, &free()).await.expect("second tour");

    // Assert
    assert!(sent_results(&mock, 3)[0].get("is_error").is_none());
}

#[tokio::test]
async fn should_answer_extra_calls_with_error_when_reply_exceeds_cap() {
    // Arrange
    let mock = MockHttpClient::new();
    let searches: Vec<(String, &str, serde_json::Value)> = (1..=10)
        .map(|index| {
            (
                format!("toolu_{index}"),
                "search_memories",
                json!({ "query": "thé" }),
            )
        })
        .collect();
    let calls: Vec<(&str, &str, serde_json::Value)> = searches
        .iter()
        .map(|(id, name, input)| (id.as_str(), *name, input.clone()))
        .collect();
    mock.push_message_stream(calling(&calls, "tool_use"));
    mock.push_message_stream(reply("Voilà.", "end_turn"));
    let (mut agent, store) = tool_agent(&mock, approving());

    // Act
    send_with(&mut agent, &settings())
        .await
        .expect("tour terminé");

    // Assert
    let results = sent_results(&mock, 1);
    let errors = results
        .iter()
        .filter(|result| result["is_error"] == true)
        .count();
    assert_eq!((results.len(), errors), (10, 2));
    assert_eq!(super::test_helpers::audit_records(&store).len(), 10);
}
