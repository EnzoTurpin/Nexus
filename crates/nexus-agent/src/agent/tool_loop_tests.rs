//! Tests de la boucle d'outils : un tour complet contre le faux serveur de l'API.

use std::sync::{Arc, Mutex};

use anthropic::transport::mock::MockHttpClient;
use anthropic::types::beta::messages::BetaMessage;
use nexus_core::{Autonomy, CapabilitySet, MicroUsd};
use nexus_storage::{ProfileStore, Role};
use serde_json::{Value, json};
use tokio::sync::mpsc::unbounded_channel;
use tokio_util::sync::CancellationToken;

use super::Agent;
use super::test_helpers::{sent_json, stored_roles};
use super::turn::MAX_TOOL_ITERATIONS;
use crate::confirmation::{ConfirmFuture, ConfirmationAnswer, ConfirmationRequest, Confirmer};
use crate::error::AgentError;
use crate::events::{TurnEvent, TurnOutcome};
use crate::settings::TurnSettings;
use crate::test_support::{
    FakeConfirmer, agent_with_tools, mock_client, reply, settings, settings_with_budget,
};
use crate::tools::registry::ToolRegistry;

/// Réponse de Claude qui appelle les outils `calls` (identifiant, nom, entrée).
fn calling(calls: &[(&str, &str, Value)], stop_reason: &str) -> BetaMessage {
    let content: Vec<Value> = calls
        .iter()
        .map(|(id, name, input)| json!({ "type": "tool_use", "id": id, "name": name, "input": input }))
        .collect();
    serde_json::from_value(json!({
        "id": "msg_tools", "type": "message", "role": "assistant",
        "model": "claude-opus-5-5", "content": content,
        "stop_reason": stop_reason, "stop_sequence": null,
        "usage": { "input_tokens": 1_000, "output_tokens": 100 }
    }))
    .expect("message valide")
}

fn remember_call(content: &str) -> BetaMessage {
    calling(
        &[("toolu_1", "remember", json!({ "content": content }))],
        "tool_use",
    )
}

fn tool_agent(
    mock: &MockHttpClient,
    confirmer: Arc<dyn Confirmer>,
) -> (Agent, Arc<Mutex<ProfileStore>>) {
    let tools = ToolRegistry::standard().expect("registre standard");
    agent_with_tools(mock_client(mock), tools, confirmer)
}

async fn send_with(agent: &mut Agent, settings: &TurnSettings) -> Result<TurnOutcome, AgentError> {
    let (sender, _receiver) = unbounded_channel();
    agent
        .send("Retiens ça", settings, &sender, &CancellationToken::new())
        .await
}

/// Blocs de résultat du dernier message envoyé dans la requête `index`.
fn sent_results(mock: &MockHttpClient, index: usize) -> Vec<Value> {
    let json = sent_json(mock, index);
    let last = json["messages"]
        .as_array()
        .expect("messages")
        .last()
        .cloned();
    last.expect("dernier message")["content"]
        .as_array()
        .expect("blocs")
        .clone()
}

fn memory_count(store: &Mutex<ProfileStore>) -> usize {
    let store = store.lock().expect("verrou libre");
    store.search_memories("thé", 10).expect("recherche").len()
}

fn approving() -> Arc<FakeConfirmer> {
    Arc::new(FakeConfirmer::answering(ConfirmationAnswer::Approved))
}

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
    let (mut agent, _store) = tool_agent(&mock, approving());
    let budget = settings_with_budget(MicroUsd::from_micros(5_000));

    // Act
    let outcome = send_with(&mut agent, &budget).await;

    // Assert
    assert!(matches!(outcome, Err(AgentError::BudgetExhausted)));
    assert_eq!(mock.requests().len(), 1);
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
        .send(
            "Retiens ça",
            &settings(),
            &sender,
            &CancellationToken::new(),
        )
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
    assert_eq!(tools, 4);
}

/// Confirmateur qui déclenche l'arrêt d'urgence pendant la question, sans jamais répondre.
struct CancellingConfirmer(CancellationToken);

impl Confirmer for CancellingConfirmer {
    fn confirm<'a>(&'a self, _request: &'a ConfirmationRequest) -> ConfirmFuture<'a> {
        self.0.cancel();
        Box::pin(std::future::pending())
    }
}

#[tokio::test]
async fn should_answer_every_call_and_cancel_turn_when_stopped_during_confirmation() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(calling(
        &[
            ("toolu_1", "remember", json!({ "content": "thé" })),
            ("toolu_2", "remember", json!({ "content": "café" })),
        ],
        "tool_use",
    ));
    mock.push_message_stream(reply("Reprenons.", "end_turn"));
    let cancel = CancellationToken::new();
    let confirmer = Arc::new(CancellingConfirmer(cancel.clone()));
    let (mut agent, _store) = tool_agent(&mock, confirmer);
    let (sender, _receiver) = unbounded_channel();

    // Act
    let outcome = agent
        .send("Retiens ça", &settings(), &sender, &cancel)
        .await;
    let next = send_with(&mut agent, &settings()).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Cancelled)));
    assert!(matches!(next, Ok(TurnOutcome::Completed)));
    let roles: Vec<Value> = sent_json(&mock, 1)["messages"]
        .as_array()
        .expect("messages")
        .iter()
        .map(|message| message["role"].clone())
        .collect();
    assert_eq!(
        roles,
        [
            json!("user"),
            json!("system"),
            json!("assistant"),
            json!("user"),
            json!("user"),
            json!("system")
        ]
    );
}
