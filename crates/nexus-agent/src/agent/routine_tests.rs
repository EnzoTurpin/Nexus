//! Tests des routines : conversation à part, plafond, capacités fermées et réponse recopiée.

use std::sync::{Arc, Mutex};

use anthropic::ErrorType;
use anthropic::transport::mock::MockHttpClient;
use nexus_core::{Autonomy, Capability, CapabilitySet, MicroUsd};
use nexus_storage::{ActionOutcome, MemoryWriter, ProfileStore, Role};
use serde_json::json;
use tokio::sync::mpsc::unbounded_channel;
use tokio_util::sync::CancellationToken;

use super::test_helpers::{
    approving, audit_records, calling, send, sent_messages, stored_roles, tool_agent,
};
use super::web_tests::{push_search, settings as web_settings};
use super::{Agent, RoutineRequest};
use crate::error::AgentError;
use crate::events::TurnOutcome;
use crate::settings::TurnSettings;
use crate::test_support::{reply, settings};

async fn run(agent: &mut Agent, cap: u64) -> Result<TurnOutcome, AgentError> {
    let request = RoutineRequest {
        text: "Résume ma journée".to_owned(),
        cap: MicroUsd::from_micros(cap),
    };
    let (sender, _receiver) = unbounded_channel();
    agent
        .run_routine(&request, &sender, &CancellationToken::new())
        .await
}

fn main_texts(store: &Mutex<ProfileStore>) -> Vec<String> {
    let store = store.lock().expect("verrou libre");
    let conversation = store
        .current_conversation()
        .expect("lue")
        .expect("conversation ouverte");
    let entries = store
        .conversation_history(conversation, 10, 1_000)
        .expect("historique lu");
    entries.into_iter().map(|entry| entry.text).collect()
}

fn tool_agent_with(mock: &MockHttpClient) -> (Agent, Arc<Mutex<ProfileStore>>) {
    tool_agent(mock, approving())
}

#[tokio::test]
async fn should_not_send_profile_conversation_when_routine_runs() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(reply("Bonjour !", "end_turn"));
    mock.push_message_stream(reply("Rien de prévu.", "end_turn"));
    let (mut agent, _store) = tool_agent_with(&mock);
    send(&mut agent, "Bonjour").await.expect("tour terminé");

    // Act
    run(&mut agent, 1_000_000).await.expect("routine terminée");

    // Assert
    assert_eq!(sent_messages(&mock, 1).len(), 2);
}

#[tokio::test]
async fn should_copy_reply_into_profile_conversation_when_routine_ends() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(reply("Rien de prévu.", "end_turn"));
    let (mut agent, store) = tool_agent_with(&mock);

    // Act
    let outcome = run(&mut agent, 1_000_000).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Completed)));
    assert_eq!(
        stored_roles(&store),
        [Role::User, Role::System, Role::Assistant]
    );
    assert_eq!(
        main_texts(&store),
        ["Routine : Résume ma journée", "Rien de prévu."]
    );
}

#[tokio::test]
async fn should_follow_routine_reply_when_next_message_is_sent() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(reply("Rien de prévu.", "end_turn"));
    mock.push_message_stream(reply("Demain non plus.", "end_turn"));
    let (mut agent, _store) = tool_agent_with(&mock);
    run(&mut agent, 1_000_000).await.expect("routine terminée");

    // Act
    let outcome = send(&mut agent, "Et demain ?").await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Completed)));
    assert_eq!(sent_messages(&mock, 1).len(), 5);
}

#[tokio::test]
async fn should_stop_before_acting_when_cap_is_reached() {
    // Arrange
    let mock = MockHttpClient::new();
    let call = ("toolu_1", "remember", json!({ "content": "thé" }));
    mock.push_message_stream(calling(&[call], "tool_use"));
    let (mut agent, store) = tool_agent_with(&mock);

    // Act
    let outcome = run(&mut agent, 1).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::RoutineCapReached)));
    assert_eq!(mock.requests().len(), 1);
    let outcomes: Vec<ActionOutcome> = audit_records(&store)
        .into_iter()
        .map(|record| record.outcome)
        .collect();
    assert_eq!(outcomes, [ActionOutcome::NotRun]);
}

#[tokio::test]
async fn should_leave_profile_conversation_open_when_routine_is_refused() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(reply("Bonjour !", "end_turn"));
    mock.push_message_stream(reply("", "refusal"));
    let (mut agent, store) = tool_agent_with(&mock);
    send(&mut agent, "Bonjour").await.expect("tour terminé");

    // Act
    let outcome = run(&mut agent, 1_000_000).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::RoutineRefused)));
    assert_eq!(
        main_texts(&store),
        [
            "Bonjour",
            "Bonjour !",
            "Routine : Résume ma journée",
            "Claude a refusé cette routine."
        ]
    );
}

#[test]
fn should_close_screen_and_input_when_state_is_a_routine() {
    // Arrange
    let all = Capability::ALL
        .into_iter()
        .fold(CapabilitySet::empty(), CapabilitySet::with);
    let free = TurnSettings {
        autonomy: Autonomy::Free,
        capabilities: all,
        ..settings()
    };
    let state = super::TurnState::routine(crate::budget::SpendCap {
        cap: MicroUsd::from_micros(1),
        mark: 0,
    });

    // Act
    let rules = state.guarded(free);

    // Assert
    let expected = all.without(Capability::Screen).without(Capability::Input);
    assert_eq!(rules.settings.capabilities, expected);
    assert_eq!(rules.settings.autonomy, Autonomy::Cautious);
}

#[tokio::test]
async fn should_leave_a_trace_when_routine_fails() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_api_error(400, ErrorType::InvalidRequest, "refus");
    let (mut agent, store) = tool_agent_with(&mock);

    // Act
    let outcome = run(&mut agent, 1_000_000).await;

    // Assert
    assert!(outcome.is_err());
    assert_eq!(
        main_texts(&store),
        [
            "Routine : Résume ma journée",
            "Routine interrompue par une erreur."
        ]
    );
}

#[tokio::test]
async fn should_mark_profile_conversation_when_routine_read_the_web() {
    // Arrange
    let mock = MockHttpClient::new();
    push_search(&mock);
    mock.push_message_stream(reply("Trois euros.", "end_turn"));
    let (mut agent, store) = tool_agent_with(&mock);
    agent.use_settings(web_settings(Autonomy::Free));

    // Act
    run(&mut agent, 1_000_000).await.expect("routine terminée");

    // Assert
    let store = store.lock().expect("verrou libre");
    let conversation = store.current_conversation().expect("lue");
    let read = store
        .outside_content(conversation.expect("conversation ouverte"))
        .expect("marque lue");
    assert!(read.is_any());
}

#[tokio::test]
async fn should_not_ask_again_when_web_search_reached_the_cap() {
    // Arrange : l'appel coûte 6 000 micro-dollars, la recherche plus de 10 000.
    let mock = MockHttpClient::new();
    push_search(&mock);
    let (mut agent, _store) = tool_agent_with(&mock);
    agent.use_settings(web_settings(Autonomy::Free));

    // Act
    let outcome = run(&mut agent, 10_000).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::RoutineCapReached)));
    assert_eq!(mock.requests().len(), 2);
}

#[tokio::test]
async fn should_say_routine_wrote_memory_when_it_remembers() {
    // Arrange
    let mock = MockHttpClient::new();
    let remember = ("toolu_1", "remember", json!({ "content": "thé" }));
    mock.push_message_stream(calling(&[remember], "tool_use"));
    mock.push_message_stream(reply("C'est retenu.", "end_turn"));
    let (mut agent, store) = tool_agent_with(&mock);

    // Act
    run(&mut agent, 1_000_000).await.expect("routine terminée");

    // Assert
    let memories = store.lock().expect("verrou").memories().expect("lus");
    assert_eq!(memories[0].source.writer, MemoryWriter::Routine);
}
