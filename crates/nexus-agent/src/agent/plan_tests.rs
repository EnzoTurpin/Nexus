//! Tests d'une tâche suivie par un plan : affichage, longueur du tour et plafond.

use anthropic::transport::mock::MockHttpClient;
use nexus_core::MicroUsd;
use nexus_storage::ActionOutcome;
use serde_json::{Value, json};
use tokio::sync::mpsc::unbounded_channel;
use tokio_util::sync::CancellationToken;

use super::limits::{MAX_PLANNED_ITERATIONS, MAX_TOOL_ITERATIONS};
use super::test_helpers::{approving, audit_records, calling, send, sent_results, tool_agent};
use super::turn::TurnState;
use crate::budget::SpendCap;
use crate::events::{TurnEvent, TurnOutcome};
use crate::test_support::reply;

fn plan(status: &str) -> Value {
    json!({ "steps": [
        { "text": "Chercher les notes", "status": status },
        { "text": "Les résumer", "status": "todo" },
    ] })
}

#[tokio::test]
async fn should_show_plan_without_audit_when_claude_writes_one() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(calling(
        &[("toolu_1", "update_plan", plan("doing"))],
        "tool_use",
    ));
    mock.push_message_stream(reply("C'est fait.", "end_turn"));
    let (mut agent, store) = tool_agent(&mock, approving());
    let (sender, mut receiver) = unbounded_channel();

    // Act
    let outcome = agent
        .send("Résume mes notes", &sender, &CancellationToken::new())
        .await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Completed)));
    let plans = std::iter::from_fn(|| receiver.try_recv().ok())
        .filter(|event| matches!(event, TurnEvent::Plan(steps) if steps.len() == 2))
        .count();
    assert_eq!(plans, 1);
    assert!(audit_records(&store).is_empty());
}

#[tokio::test]
async fn should_go_past_usual_limit_when_task_has_a_plan() {
    // Arrange
    let mock = MockHttpClient::new();
    for _ in 0..=MAX_TOOL_ITERATIONS {
        let call = ("toolu_1", "update_plan", plan("doing"));
        mock.push_message_stream(calling(&[call], "tool_use"));
    }
    mock.push_message_stream(reply("C'est fait.", "end_turn"));
    let (mut agent, _store) = tool_agent(&mock, approving());

    // Act
    let outcome = send(&mut agent, "Résume mes notes").await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Completed)));
}

#[tokio::test]
async fn should_stop_before_acting_when_task_cap_is_reached() {
    // Arrange
    let mock = MockHttpClient::new();
    let call = ("toolu_1", "update_plan", plan("doing"));
    mock.push_message_stream(calling(&[call], "tool_use"));
    let remember = ("toolu_2", "remember", json!({ "content": "thé" }));
    let mut costly = calling(&[remember], "tool_use");
    costly.usage.output_tokens = 30_000;
    mock.push_message_stream(costly);
    let (mut agent, store) = tool_agent(&mock, approving());

    // Act
    let outcome = send(&mut agent, "Retiens tout").await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::TaskCapReached)));
    let outcomes: Vec<ActionOutcome> = audit_records(&store)
        .into_iter()
        .map(|record| record.outcome)
        .collect();
    assert_eq!(outcomes, [ActionOutcome::NotRun]);
}

#[tokio::test]
async fn should_tell_claude_when_plan_is_refused() {
    // Arrange
    let mock = MockHttpClient::new();
    let call = ("toolu_1", "update_plan", json!({ "steps": [] }));
    mock.push_message_stream(calling(&[call], "tool_use"));
    mock.push_message_stream(reply("Tant pis.", "end_turn"));
    let (mut agent, _store) = tool_agent(&mock, approving());

    // Act
    send(&mut agent, "Résume mes notes").await.expect("tour");

    // Assert
    assert_eq!(sent_results(&mock, 1)[0]["is_error"], true);
}

fn push_plan(mock: &MockHttpClient, status: &str, output_tokens: i64) {
    let mut asked = calling(&[("toolu_1", "update_plan", plan(status))], "tool_use");
    asked.usage.output_tokens = output_tokens;
    mock.push_message_stream(asked);
}

#[tokio::test]
async fn should_keep_counting_when_plan_is_rewritten() {
    // Arrange : 0,30 $ puis 0,30 $ après le premier plan.
    let mock = MockHttpClient::new();
    push_plan(&mock, "todo", 100);
    push_plan(&mock, "doing", 15_000);
    push_plan(&mock, "done", 15_000);
    let (mut agent, _store) = tool_agent(&mock, approving());

    // Act
    let outcome = send(&mut agent, "Résume mes notes").await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::TaskCapReached)));
}

#[tokio::test]
async fn should_stop_after_thirty_series_when_task_has_a_plan() {
    // Arrange
    let mock = MockHttpClient::new();
    for _ in 0..=MAX_PLANNED_ITERATIONS {
        push_plan(&mock, "doing", 10);
    }
    let (mut agent, _store) = tool_agent(&mock, approving());

    // Act
    let outcome = send(&mut agent, "Résume mes notes").await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::ToolLimitReached)));
}

#[tokio::test]
async fn should_show_last_plan_when_limit_is_reached() {
    // Arrange
    let mock = MockHttpClient::new();
    push_plan(&mock, "doing", 100);
    push_plan(&mock, "done", 30_000);
    let (mut agent, _store) = tool_agent(&mock, approving());
    let (sender, mut receiver) = unbounded_channel();

    // Act
    let outcome = agent
        .send("Résume mes notes", &sender, &CancellationToken::new())
        .await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::TaskCapReached)));
    let plans = std::iter::from_fn(|| receiver.try_recv().ok())
        .filter(|event| matches!(event, TurnEvent::Plan(_)))
        .count();
    assert_eq!(plans, 2);
}

#[tokio::test]
async fn should_refuse_side_request_when_task_cap_is_reached() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(reply("Bonjour.", "end_turn"));
    let (mut agent, _store) = tool_agent(&mock, approving());
    send(&mut agent, "Bonjour").await.expect("tour terminé");
    let mut state = TurnState::default();
    state.follow_task(SpendCap {
        cap: MicroUsd::from_micros(1),
        mark: 0,
    });
    let (sender, _receiver) = unbounded_channel();
    let cancel = CancellationToken::new();

    // Act
    let side = agent.tool_context(state.link(&sender, &cancel)).side;

    // Assert
    assert!(side.check_budget().await.is_err());
}
