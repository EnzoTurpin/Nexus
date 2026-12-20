//! Tests des réglages relus pendant un tour : un changement fait par la session s'applique à
//! la requête ou à l'appel d'outil suivant, sans attendre le prochain message.

use std::sync::Arc;
use std::sync::Mutex;

use anthropic::transport::mock::MockHttpClient;
use nexus_core::{CapabilitySet, MicroUsd};
use serde_json::json;
use tokio::sync::mpsc::unbounded_channel;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use super::Agent;
use super::test_helpers::{calling, memory_count, remember_call, sent_results, tool_agent};
use crate::confirmation::{ConfirmFuture, ConfirmationAnswer, ConfirmationRequest, Confirmer};
use crate::error::AgentError;
use crate::events::TurnOutcome;
use crate::settings::TurnSettings;
use crate::test_support::{reply, settings, settings_with_budget};

/// Confirmateur qui approuve, puis remplace les réglages du profil par `next`, comme si la
/// famille les changeait pendant que la question est affichée.
struct ChangingSettings {
    sender: watch::Sender<TurnSettings>,
    next: TurnSettings,
    asked: Mutex<usize>,
}

impl ChangingSettings {
    fn new(sender: watch::Sender<TurnSettings>, next: TurnSettings) -> Arc<Self> {
        Arc::new(Self {
            sender,
            next,
            asked: Mutex::new(0),
        })
    }

    fn asked(&self) -> usize {
        *self.asked.lock().expect("verrou libre")
    }
}

impl Confirmer for ChangingSettings {
    fn confirm<'a>(&'a self, _request: &'a ConfirmationRequest) -> ConfirmFuture<'a> {
        *self.asked.lock().expect("verrou libre") += 1;
        self.sender.send_replace(self.next);
        Box::pin(async { ConfirmationAnswer::Approved })
    }
}

/// Agent à outils dont les réglages viennent d'un canal que le confirmateur modifie.
fn agent_changing_to(
    mock: &MockHttpClient,
    next: TurnSettings,
) -> (
    Agent,
    Arc<Mutex<nexus_storage::ProfileStore>>,
    Arc<ChangingSettings>,
) {
    let (sender, receiver) = watch::channel(settings());
    let confirmer = ChangingSettings::new(sender, next);
    let (mut agent, store) = tool_agent(mock, confirmer.clone());
    agent.settings = receiver;
    (agent, store, confirmer)
}

async fn send(agent: &mut Agent) -> Result<TurnOutcome, AgentError> {
    let (sender, _receiver) = unbounded_channel();
    agent
        .send("Retiens ça", &sender, &CancellationToken::new())
        .await
}

#[tokio::test]
async fn should_deny_next_call_when_capability_withdrawn_during_turn() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(remember_call("Maman aime le thé"));
    mock.push_message_stream(calling(
        &[(
            "toolu_2",
            "remember",
            json!({ "content": "Melvyn aime le thé" }),
        )],
        "tool_use",
    ));
    mock.push_message_stream(reply("D'accord.", "end_turn"));
    let withdrawn = TurnSettings {
        capabilities: CapabilitySet::empty(),
        ..settings()
    };
    let (mut agent, store, confirmer) = agent_changing_to(&mock, withdrawn);

    // Act
    let outcome = send(&mut agent).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Completed)));
    assert_eq!(sent_results(&mock, 2)[0]["is_error"], true);
    assert_eq!((confirmer.asked(), memory_count(&store)), (1, 1));
}

#[tokio::test]
async fn should_stop_before_next_request_when_budget_lowered_during_turn() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(remember_call("Maman aime le thé"));
    mock.push_message_stream(reply("C'est noté.", "end_turn"));
    let exhausted = settings_with_budget(MicroUsd::from_micros(0));
    let (mut agent, _store, _confirmer) = agent_changing_to(&mock, exhausted);

    // Act
    let outcome = send(&mut agent).await;

    // Assert
    assert!(matches!(outcome, Err(AgentError::BudgetExhausted)));
    assert_eq!(mock.requests().len(), 1);
}

#[test]
fn should_be_sendable_when_turn_runs_on_another_thread() {
    // Arrange
    fn assert_send<T: Send>(_: &T) {}
    let mock = MockHttpClient::new();
    let (mut agent, _store) = crate::test_support::mock_agent(&mock);
    let (sender, _receiver) = unbounded_channel();
    let cancel = CancellationToken::new();

    // Act
    let turn = agent.send("Bonjour", &sender, &cancel);

    // Assert : l'application lance chaque tour depuis une tâche tokio, qui exige `Send`.
    assert_send(&turn);
}
