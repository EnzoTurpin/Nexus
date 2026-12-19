//! Tests de la boucle d'un tour : réponses coupées, erreurs et refus après un appel d'outil.

use anthropic::ErrorType;
use anthropic::transport::mock::MockHttpClient;
use nexus_storage::{ActionOutcome, Role};
use serde_json::{Value, json};

use super::test_helpers::{
    approving, audit_records, calling, send_with, sent_messages, sent_results, stored_roles,
    tool_agent,
};
use crate::error::AgentError;
use crate::events::TurnOutcome;
use crate::test_support::{reply, settings};

fn search_call(id: &str) -> (&str, &'static str, Value) {
    (id, "search_memories", json!({ "query": "thé" }))
}

/// Événements d'une réponse coupée au milieu de l'entrée d'un appel de `remember`.
fn cut_call_events() -> Vec<(String, Value)> {
    [
        json!({ "type": "message_start", "message": {
            "id": "msg_cut", "type": "message", "role": "assistant",
            "model": "claude-opus-5-5", "content": [], "stop_reason": null,
            "stop_sequence": null, "usage": { "input_tokens": 1_000, "output_tokens": 1 } } }),
        json!({ "type": "content_block_start", "index": 0, "content_block": {
            "type": "tool_use", "id": "toolu_1", "name": "remember", "input": {} } }),
        json!({ "type": "content_block_delta", "index": 0,
                "delta": { "type": "input_json_delta", "partial_json": "{\"content\": \"th" } }),
        json!({ "type": "message_delta",
                "delta": { "stop_reason": "max_tokens", "stop_sequence": null },
                "usage": { "output_tokens": 32_000 } }),
        json!({ "type": "message_stop" }),
    ]
    .into_iter()
    .map(|event| (event["type"].as_str().unwrap_or("").to_owned(), event))
    .collect()
}

#[tokio::test]
async fn should_store_empty_input_and_error_result_when_tool_input_cut() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_events(cut_call_events());
    mock.push_message_stream(reply("Reprenons.", "end_turn"));
    let (mut agent, store) = tool_agent(&mock, approving());
    let outcome = send_with(&mut agent, &settings()).await;

    // Act
    send_with(&mut agent, &settings())
        .await
        .expect("tour suivant");

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Truncated)));
    let messages = sent_messages(&mock, 1);
    assert_eq!(messages[2]["content"][0]["input"], json!({}));
    assert_eq!(messages[3]["content"][0]["is_error"], true);
    assert_eq!(audit_records(&store)[0].outcome, ActionOutcome::NotRun);
}

#[tokio::test]
async fn should_fail_and_keep_results_when_api_fails_at_second_iteration() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(calling(&[search_call("toolu_1")], "tool_use"));
    mock.push_api_error(500, ErrorType::Api, "panne");
    let (mut agent, store) = tool_agent(&mock, approving());

    // Act
    let outcome = send_with(&mut agent, &settings()).await;

    // Assert
    assert!(matches!(outcome, Err(AgentError::Api { status: 500 })));
    assert_eq!(stored_roles(&store).last(), Some(&Role::User));
    assert_eq!(audit_records(&store)[0].outcome, ActionOutcome::Succeeded);
}

#[tokio::test]
async fn should_archive_and_keep_audit_when_refused_at_second_iteration() {
    // Arrange
    let mock = MockHttpClient::new();
    mock.push_message_stream(calling(&[search_call("toolu_1")], "tool_use"));
    mock.push_message_stream(reply("", "refusal"));
    let (mut agent, store) = tool_agent(&mock, approving());

    // Act
    let outcome = send_with(&mut agent, &settings()).await;

    // Assert
    assert!(matches!(outcome, Ok(TurnOutcome::Refused)));
    let current = store.lock().expect("verrou libre").current_conversation();
    assert_eq!(current.expect("conversation lue"), None);
    assert_eq!(audit_records(&store).len(), 1);
}

#[tokio::test]
async fn should_return_results_in_call_order_when_reply_has_several_calls() {
    // Arrange
    let mock = MockHttpClient::new();
    let calls = [search_call("toolu_b"), search_call("toolu_a")];
    mock.push_message_stream(calling(&calls, "tool_use"));
    mock.push_message_stream(reply("Voilà.", "end_turn"));
    let (mut agent, _store) = tool_agent(&mock, approving());

    // Act
    send_with(&mut agent, &settings())
        .await
        .expect("tour terminé");

    // Assert
    let ids: Vec<Value> = sent_results(&mock, 1)
        .iter()
        .map(|result| result["tool_use_id"].clone())
        .collect();
    assert_eq!(ids, [json!("toolu_b"), json!("toolu_a")]);
}
