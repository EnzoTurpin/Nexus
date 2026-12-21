//! Tests de l'arrêt d'urgence pendant la boucle d'outils.

use std::sync::{Arc, Mutex};

use anthropic::transport::mock::MockHttpClient;
use jiff::Timestamp;
use nexus_core::Clock;
use nexus_core::{Autonomy, Decision, MicroUsd};
use nexus_storage::{ActionOutcome, Role, UserResponse};
use serde_json::{Value, json};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tokio_util::sync::CancellationToken;

use super::test_helpers::{
    CancellingConfirmer, approving, audit_records, calling, remember_call, send_with, sent_json,
    stored_roles, tool_agent,
};
use crate::confirmation::{ConfirmFuture, ConfirmationAnswer, ConfirmationRequest, Confirmer};
use crate::events::{TurnEvent, TurnOutcome};
use crate::settings::TurnSettings;
use crate::test_support::{agent_with_clock, mock_client, reply, settings, settings_with_budget};
use crate::tools::registry::ToolRegistry;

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
    let outcome = agent.send("Retiens ça", &sender, &cancel).await;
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

#[tokio::test]
async fn should_audit_every_call_as_cancelled_when_stopped_during_confirmation() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(calling(
        &[
            ("toolu_1", "remember", json!({ "content": "thé" })),
            ("toolu_2", "remember", json!({ "content": "café" })),
        ],
        "tool_use",
    ));
    let cancel = CancellationToken::new();
    let (mut agent, store) = tool_agent(&mock, Arc::new(CancellingConfirmer(cancel.clone())));
    let (sender, _receiver) = unbounded_channel();

    // Act
    agent
        .send("Retiens ça", &sender, &cancel)
        .await
        .expect("tour annulé");

    // Assert
    let audited: Vec<(Option<String>, ActionOutcome)> = audit_records(&store)
        .into_iter()
        .map(|record| (record.call_id, record.outcome))
        .collect();
    assert_eq!(
        audited,
        [
            (Some("toolu_1".to_owned()), ActionOutcome::Cancelled),
            (Some("toolu_2".to_owned()), ActionOutcome::Cancelled)
        ]
    );
    assert!(
        audit_records(&store)
            .iter()
            .all(|record| record.decision == Decision::Confirm)
    );
}

#[tokio::test]
async fn should_cancel_before_budget_check_when_stopped_during_last_call() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(remember_call("Maman aime le thé"));
    let cancel = CancellationToken::new();
    let (sender, receiver) = unbounded_channel();
    // L'agent lit l'horloge juste après avoir annoncé l'appel : l'arrêt tombe pendant son
    // exécution, sans dépendre de l'ordre des tâches.
    let clock = Arc::new(StopOnToolCall {
        events: Mutex::new(receiver),
        cancel: cancel.clone(),
    });
    let tools = ToolRegistry::standard().expect("registre standard");
    let (mut agent, store) = agent_with_clock(mock_client(&mock), tools, approving(), clock);
    let free = TurnSettings {
        autonomy: Autonomy::Free,
        ..settings_with_budget(MicroUsd::from_micros(5_000))
    };
    agent.use_settings(free);

    // Act
    let outcome = agent.send("Retiens ça", &sender, &cancel).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Cancelled)));
    assert_eq!(mock.requests().len(), 1);
    assert_eq!(stored_roles(&store).last(), Some(&Role::User));
}

#[tokio::test]
async fn should_answer_remaining_calls_with_emergency_message_when_stopped() {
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
    let (mut agent, _store) = tool_agent(&mock, Arc::new(CancellingConfirmer(cancel.clone())));
    let (sender, _receiver) = unbounded_channel();
    agent
        .send("Retiens ça", &sender, &cancel)
        .await
        .expect("tour annulé");

    // Act
    send_with(&mut agent, &settings())
        .await
        .expect("tour suivant");

    // Assert
    let messages = sent_json(&mock, 1)["messages"].clone();
    let results: Vec<&Value> = messages[3]["content"]
        .as_array()
        .expect("résultats")
        .iter()
        .map(|block| &block["content"])
        .collect();
    let emergency = json!("Arrêt d'urgence : cet appel n'a pas été exécuté.");
    assert_eq!(results, [&emergency, &emergency]);
}

/// Horloge fixe qui déclenche l'arrêt d'urgence dès qu'elle voit passer un appel d'outil.
struct StopOnToolCall {
    events: Mutex<UnboundedReceiver<TurnEvent>>,
    cancel: CancellationToken,
}

impl Clock for StopOnToolCall {
    fn now(&self) -> Timestamp {
        let mut events = self.events.lock().expect("verrou libre");
        while let Ok(event) = events.try_recv() {
            if matches!(event, TurnEvent::ToolCall(_)) {
                self.cancel.cancel();
            }
        }
        crate::test_support::now()
    }
}

/// Confirmateur qui approuve et déclenche l'arrêt d'urgence dans le même geste.
struct ApprovingThenStopping(CancellationToken);

impl Confirmer for ApprovingThenStopping {
    fn confirm<'a>(&'a self, _request: &'a ConfirmationRequest) -> ConfirmFuture<'a> {
        // L'arrêt arrive pendant que la réponse est rendue, pas avant la question.
        Box::pin(async move {
            self.0.cancel();
            ConfirmationAnswer::Approved
        })
    }
}

#[tokio::test]
async fn should_audit_approval_once_when_stopped_right_after_approving() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(remember_call("Maman aime le thé"));
    let cancel = CancellationToken::new();
    let confirmer = Arc::new(ApprovingThenStopping(cancel.clone()));
    let (mut agent, store) = tool_agent(&mock, confirmer);
    let (sender, _receiver) = unbounded_channel();

    // Act
    let outcome = agent.send("Retiens ça", &sender, &cancel).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Cancelled)));
    let audited: Vec<_> = audit_records(&store)
        .iter()
        .map(|record| (record.user_response, record.outcome))
        .collect();
    assert_eq!(
        audited,
        [(Some(UserResponse::Approved), ActionOutcome::Cancelled)]
    );
}
