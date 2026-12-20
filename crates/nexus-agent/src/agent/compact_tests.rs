//! Tests de la compaction après un tour : seuil, coupure, échecs et coût.

use anthropic::ErrorType;
use anthropic::transport::mock::MockHttpClient;
use anthropic::types::beta::messages::BetaMessage;
use nexus_core::MicroUsd;
use serde_json::json;
use tokio::sync::mpsc::unbounded_channel;
use tokio_util::sync::CancellationToken;

use super::compact::needs_compaction;
use super::test_helpers::{monthly_spend, send, sent_json, sent_messages};
use super::turn::TurnState;
use crate::compaction::COMPACT_AT_INPUT_TOKENS;
use crate::events::{TurnEvent, TurnOutcome};
use crate::test_support::{compaction_reply, mock_agent, reply, settings, settings_with_budget};

/// Réponse finale dont le contexte dépasse le seuil de compaction.
fn long_reply() -> BetaMessage {
    serde_json::from_value(json!({
        "id": "msg_long", "type": "message", "role": "assistant",
        "model": "claude-opus-5-5",
        "content": [{ "type": "text", "text": "Voilà." }],
        "stop_reason": "end_turn", "stop_sequence": null,
        "usage": { "input_tokens": 250_000, "output_tokens": 100 }
    }))
    .expect("message valide")
}

#[tokio::test]
async fn should_request_summary_when_context_exceeds_threshold() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(long_reply());
    mock.push_message_stream(compaction_reply("Résumé"));
    let (mut agent, _store) = mock_agent(&mock);

    // Act
    send(&mut agent, "Bonjour").await.expect("tour mené");

    // Assert
    assert_eq!(sent_json(&mock, 1)["compaction"]["type"], "summarize");
}

#[tokio::test]
async fn should_not_compact_when_context_under_threshold() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(reply("Salut", "end_turn"));
    let (mut agent, _store) = mock_agent(&mock);

    // Act
    send(&mut agent, "Bonjour").await.expect("tour mené");

    // Assert
    assert_eq!(mock.requests().len(), 1);
}

#[tokio::test]
async fn should_send_summary_first_when_turn_follows_compaction() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(long_reply());
    mock.push_message_stream(compaction_reply("Résumé"));
    mock.push_message_stream(reply("Salut", "end_turn"));
    let (mut agent, _store) = mock_agent(&mock);
    send(&mut agent, "Bonjour").await.expect("premier tour");

    // Act
    send(&mut agent, "Et ensuite ?").await.expect("second tour");

    // Assert
    assert_eq!(
        sent_messages(&mock, 2)[0]["content"][0]["type"],
        "compaction"
    );
}

#[tokio::test]
async fn should_send_only_new_turn_after_summary_when_conversation_fully_compacted() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(long_reply());
    mock.push_message_stream(compaction_reply("Résumé"));
    mock.push_message_stream(reply("Salut", "end_turn"));
    let (mut agent, _store) = mock_agent(&mock);
    send(&mut agent, "Bonjour").await.expect("premier tour");

    // Act
    send(&mut agent, "Et ensuite ?").await.expect("second tour");

    // Assert
    assert_eq!(sent_messages(&mock, 2).len(), 3);
}

#[tokio::test]
async fn should_keep_last_two_turns_when_compacting() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(reply("Un", "end_turn"));
    mock.push_message_stream(reply("Deux", "end_turn"));
    mock.push_message_stream(long_reply());
    mock.push_message_stream(compaction_reply("Résumé"));
    mock.push_message_stream(reply("Quatre", "end_turn"));
    let (mut agent, _store) = mock_agent(&mock);
    for text in ["un", "deux", "trois"] {
        send(&mut agent, text).await.expect("tour mené");
    }

    // Act
    send(&mut agent, "quatre").await.expect("quatrième tour");

    // Assert
    assert_eq!(sent_messages(&mock, 3).len(), 3);
    assert_eq!(sent_messages(&mock, 4).len(), 9);
}

#[tokio::test]
async fn should_keep_completed_outcome_when_compaction_fails() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(long_reply());
    mock.push_api_error(500, ErrorType::Api, "panne");
    let (mut agent, _store) = mock_agent(&mock);

    // Act
    let outcome = send(&mut agent, "Bonjour").await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Completed)));
}

#[tokio::test]
async fn should_keep_full_history_when_compaction_failed() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(long_reply());
    mock.push_api_error(500, ErrorType::Api, "panne");
    mock.push_message_stream(reply("Salut", "end_turn"));
    let (mut agent, _store) = mock_agent(&mock);
    send(&mut agent, "Bonjour").await.expect("premier tour");

    // Act
    send(&mut agent, "Et ensuite ?")
        .await
        .expect("tour suivant");

    // Assert
    assert_eq!(sent_messages(&mock, 2)[0]["content"], "Bonjour");
}

#[tokio::test]
async fn should_keep_history_when_compaction_returns_no_summary() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(long_reply());
    mock.push_message_stream(reply("", "refusal"));
    mock.push_message_stream(reply("Salut", "end_turn"));
    let (mut agent, _store) = mock_agent(&mock);
    send(&mut agent, "Bonjour").await.expect("premier tour");

    // Act
    send(&mut agent, "Et ensuite ?").await.expect("second tour");

    // Assert
    assert_eq!(sent_messages(&mock, 2)[0]["content"], "Bonjour");
}

#[tokio::test]
async fn should_bill_compaction_when_summary_returned() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(long_reply());
    mock.push_message_stream(compaction_reply("Résumé"));
    let (mut agent, store) = mock_agent(&mock);

    // Act
    send(&mut agent, "Bonjour").await.expect("tour mené");

    // Assert
    assert_eq!(monthly_spend(&store), MicroUsd::from_micros(1_842_000));
}

#[tokio::test]
async fn should_emit_compacting_event_when_compacting() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(long_reply());
    mock.push_message_stream(compaction_reply("Résumé"));
    let (mut agent, _store) = mock_agent(&mock);
    let (sender, mut receiver) = unbounded_channel();

    // Act
    agent
        .send("Bonjour", &settings(), &sender, &CancellationToken::new())
        .await
        .expect("tour mené");

    // Assert
    let mut events = Vec::new();
    while let Ok(event) = receiver.try_recv() {
        events.push(event);
    }
    assert!(events.contains(&TurnEvent::Compacting));
}

#[tokio::test]
async fn should_not_relay_text_when_compaction_reply_contains_text() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(long_reply());
    mock.push_message_stream(reply("Texte inattendu", "compaction"));
    let (mut agent, _store) = mock_agent(&mock);
    let (sender, mut receiver) = unbounded_channel();

    // Act
    agent
        .send("Bonjour", &settings(), &sender, &CancellationToken::new())
        .await
        .expect("tour mené");

    // Assert
    let events: Vec<TurnEvent> = std::iter::from_fn(|| receiver.try_recv().ok()).collect();
    assert_eq!(events.last(), Some(&TurnEvent::Compacting));
}

#[test]
fn should_compact_when_turn_stopped_on_tool_limit_over_threshold() {
    // Arrange
    let state = TurnState::with_context_tokens(COMPACT_AT_INPUT_TOKENS);

    // Act
    let needed = needs_compaction(TurnOutcome::ToolLimitReached, &state);

    // Assert
    assert!(needed);
}

#[test]
fn should_compact_when_reply_truncated_over_threshold() {
    // Arrange
    let state = TurnState::with_context_tokens(COMPACT_AT_INPUT_TOKENS);

    // Act
    let needed = needs_compaction(TurnOutcome::Truncated, &state);

    // Assert
    assert!(needed);
}

#[test]
fn should_not_compact_when_turn_cancelled() {
    // Arrange
    let state = TurnState::with_context_tokens(COMPACT_AT_INPUT_TOKENS);

    // Act
    let needed = needs_compaction(TurnOutcome::Cancelled, &state);

    // Assert
    assert!(!needed);
}

#[test]
fn should_not_compact_when_conversation_refused() {
    // Arrange
    let state = TurnState::with_context_tokens(COMPACT_AT_INPUT_TOKENS);

    // Act
    let needed = needs_compaction(TurnOutcome::Refused, &state);

    // Assert
    assert!(!needed);
}

#[tokio::test]
async fn should_skip_compaction_when_budget_exhausted_by_turn() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(long_reply());
    let (mut agent, _store) = mock_agent(&mock);
    let (sender, _receiver) = unbounded_channel();
    let budget = settings_with_budget(MicroUsd::from_micros(500_000));

    // Act
    let outcome = agent
        .send("Bonjour", &budget, &sender, &CancellationToken::new())
        .await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Completed)));
    assert_eq!(mock.requests().len(), 1);
}
