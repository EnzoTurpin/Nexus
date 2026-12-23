//! Tests des lignes de coût.

use nexus_core::MicroUsd;
use serde_json::json;

use super::*;
use crate::model::MODEL;

const OPUS: &str = "claude-opus-5-5";

fn usage(value: Value) -> BetaUsage {
    serde_json::from_value(value).expect("usage valide")
}

#[test]
fn should_record_single_line_when_usage_has_no_iterations() {
    // Arrange
    let usage = usage(json!({ "input_tokens": 1_000_000, "output_tokens": 0 }));

    // Act
    let records = usage_records(&usage, OPUS, OPUS).expect("coût calculé");

    // Assert
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].cost, MicroUsd::from_micros(4_000_000));
}

#[test]
fn should_record_one_line_per_iteration_when_turn_fell_back() {
    // Arrange
    let usage = usage(json!({
        "input_tokens": 10, "output_tokens": 10,
        "iterations": [
            { "type": "message", "model": OPUS, "input_tokens": 10, "output_tokens": 5,
              "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 },
            { "type": "fallback_message", "model": "claude-opus-5", "input_tokens": 10,
              "output_tokens": 10, "cache_creation_input_tokens": 0,
              "cache_read_input_tokens": 0 }
        ]
    }));

    // Act
    let records = usage_records(&usage, OPUS, "claude-opus-5").expect("coût calculé");

    // Assert
    let models: Vec<&str> = records.iter().map(|record| record.model.as_str()).collect();
    assert_eq!(models, [OPUS, "claude-opus-5"]);
}

#[test]
fn should_bill_fallback_iteration_at_its_model_tariff_when_fallback_served() {
    // Arrange
    let usage = usage(json!({
        "input_tokens": 0, "output_tokens": 1_000_000,
        "iterations": [
            { "type": "fallback_message", "model": "claude-sonnet-5-5", "input_tokens": 0,
              "output_tokens": 1_000_000, "cache_creation_input_tokens": 0,
              "cache_read_input_tokens": 0 }
        ]
    }));

    // Act
    let records = usage_records(&usage, OPUS, "claude-sonnet-5-5").expect("coût calculé");

    // Assert
    assert_eq!(records[0].cost, MicroUsd::from_micros(10_000_000));
}

#[test]
fn should_include_compaction_iteration_when_present() {
    // Arrange
    let usage = usage(json!({
        "input_tokens": 0, "output_tokens": 0,
        "iterations": [
            { "type": "compaction", "input_tokens": 1_000_000, "output_tokens": 0,
              "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 },
            { "type": "message", "input_tokens": 0, "output_tokens": 0,
              "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 }
        ]
    }));

    // Act
    let records = usage_records(&usage, OPUS, OPUS).expect("coût calculé");

    // Assert
    assert_eq!(records[0].cost, MicroUsd::from_micros(4_000_000));
}

#[test]
fn should_use_default_model_when_iteration_has_no_model() {
    // Arrange
    let usage = usage(json!({
        "input_tokens": 0, "output_tokens": 0,
        "iterations": [
            { "type": "message", "input_tokens": 1, "output_tokens": 1,
              "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 }
        ]
    }));

    // Act
    let records = usage_records(&usage, OPUS, "claude-opus-5").expect("coût calculé");

    // Assert
    assert_eq!(records[0].model, OPUS);
}

#[test]
fn should_split_cache_writes_by_ttl_when_breakdown_present() {
    // Arrange : 1 M jetons écrits pour 1 h, au tarif de 8 $.
    let usage = usage(json!({
        "input_tokens": 0, "output_tokens": 0,
        "cache_creation_input_tokens": 1_000_000,
        "cache_creation": { "ephemeral_5m_input_tokens": 0,
                            "ephemeral_1h_input_tokens": 1_000_000 }
    }));

    // Act
    let records = usage_records(&usage, OPUS, OPUS).expect("coût calculé");

    // Assert
    assert_eq!(records[0].cost, MicroUsd::from_micros(8_000_000));
}

#[test]
fn should_bill_cache_writes_at_five_minutes_when_breakdown_absent() {
    // Arrange
    let usage = usage(json!({
        "input_tokens": 0, "output_tokens": 0, "cache_creation_input_tokens": 1_000_000
    }));

    // Act
    let records = usage_records(&usage, OPUS, OPUS).expect("coût calculé");

    // Assert
    assert_eq!(records[0].cost, MicroUsd::from_micros(5_000_000));
}

fn partial_reply(content: Value, output_tokens: i64) -> Partial {
    let message = serde_json::from_value(json!({
        "id": "msg_test", "type": "message", "role": "assistant", "model": OPUS,
        "content": content, "stop_reason": null, "stop_sequence": null,
        "usage": { "input_tokens": 0, "output_tokens": output_tokens }
    }))
    .expect("message valide");
    Partial {
        message: Some(Box::new(message)),
        request_chars: None,
    }
}

fn total_output(records: &[UsageRecord]) -> u64 {
    records.iter().map(|record| record.output_tokens).sum()
}

#[test]
fn should_estimate_output_from_received_content_when_reply_interrupted() {
    // Arrange : le contenu sérialisé fait bien plus de 3 caractères par jeton annoncé.
    let text = "a".repeat(3_000);
    let partial = partial_reply(json!([{ "type": "text", "text": text }]), 1);

    // Act
    let records = estimated_records(&partial, &MODEL).expect("coût estimé");

    // Assert
    assert!(total_output(&records) >= 1_000);
}

/// Réponse interrompue juste après avoir reçu une page dont le contenu est `source`.
fn partial_page(source: Value) -> Partial {
    let page = json!({ "type": "document", "title": null, "citations": null, "source": source });
    partial_reply(
        json!([{ "type": "web_fetch_tool_result", "tool_use_id": "srvtoolu_1", "content": {
            "type": "web_fetch_result", "url": "https://example.com/a",
            "retrieved_at": null, "content": page } }]),
        1,
    )
}

#[test]
fn should_count_received_page_as_bounded_input_when_reply_interrupted() {
    // Arrange
    let partial = partial_page(json!({
        "type": "text", "media_type": "text/plain", "data": "a".repeat(300_000)
    }));

    // Act
    let records = estimated_records(&partial, &MODEL).expect("coût estimé");

    // Assert
    assert!(total_output(&records) < 10);
    assert!((40_000..50_000).contains(&records[0].input_tokens));
}

#[test]
fn should_estimate_pdf_from_its_size_when_reply_interrupted() {
    // Arrange : 900 000 caractères en base64, soit 300 000 jetons.
    let partial = partial_page(json!({
        "type": "base64", "media_type": "application/pdf", "data": "A".repeat(900_000)
    }));

    // Act
    let records = estimated_records(&partial, &MODEL).expect("coût estimé");

    // Assert
    assert!((300_000..310_000).contains(&records[0].input_tokens));
}

#[test]
fn should_keep_reported_output_when_larger_than_estimate() {
    // Arrange
    let partial = partial_reply(json!([]), 50_000);

    // Act
    let records = estimated_records(&partial, &MODEL).expect("coût estimé");

    // Assert
    assert_eq!(total_output(&records), 50_000);
}

#[test]
fn should_estimate_input_from_request_size_when_no_reply_received() {
    // Arrange : 3 000 caractères, soit 1 000 jetons à 4 $ par million.
    let partial = Partial {
        message: None,
        request_chars: Some(3_000),
    };

    // Act
    let records = estimated_records(&partial, &MODEL).expect("coût estimé");

    // Assert
    assert_eq!(records[0].cost, MicroUsd::from_micros(4_000));
}

#[test]
fn should_count_fixed_price_when_request_holds_heavy_image() {
    // Arrange
    let source = json!({ "type": "base64", "data": "A".repeat(1_000_000) });
    let request = json!({ "messages": [{ "content": [{ "type": "image", "source": source }] }] });

    // Act
    let chars = estimated_chars(&request).expect("taille estimée");

    // Assert
    let image = usize::from(MAX_IMAGE_TOKENS) * CHARS_PER_TOKEN;
    assert!((image..image + 100).contains(&chars));
}

#[test]
fn should_record_nothing_when_request_never_left() {
    // Arrange
    let partial = Partial::default();

    // Act
    let records = estimated_records(&partial, &MODEL).expect("coût estimé");

    // Assert
    assert!(records.is_empty());
}

#[test]
fn should_fail_when_token_count_is_negative() {
    // Arrange
    let usage = usage(json!({ "input_tokens": -1, "output_tokens": 0 }));

    // Act
    let result = usage_records(&usage, OPUS, OPUS);

    // Assert
    assert!(matches!(result, Err(AgentError::InvalidResponse)));
}

#[test]
fn should_count_search_when_reply_stopped_before_its_result() {
    // Arrange
    let content = [
        json!({ "type": "server_tool_use", "id": "srvtoolu_1", "name": "web_search",
                           "input": { "query": "thé" } }),
    ];
    let mut message = crate::test_support::search_reply(&content, "end_turn");
    message.usage.server_tool_use = None;
    let partial = Partial {
        message: Some(Box::new(message)),
        request_chars: None,
    };

    // Act
    let records = estimated_records(&partial, &MODEL).expect("coût estimé");

    // Assert
    let searches: Vec<_> = records
        .iter()
        .filter(|record| record.model == WEB_SEARCH)
        .map(|record| record.cost)
        .collect();
    assert_eq!(searches, [web_search_cost(1)]);
}
