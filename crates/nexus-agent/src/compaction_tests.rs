//! Tests de la compaction : seuil, coupure, requête et résumé.

use anthropic::types::beta::messages::BetaUsage;
use jiff::Timestamp;
use nexus_storage::{Configuration, NewCompaction, NewMessage, ProfileStore, RequestContext, Role};
use serde_json::{Value, json};

use crate::compaction::{
    COMPACT_AT_INPUT_TOKENS, Cut, build_compaction_request, context_tokens, cut_point, summary,
};
use crate::test_support::{compaction_reply, reply};

/// Entrée à enregistrer : un message, ou un résumé quand le rôle est `None`.
type Entry = (Option<Role>, Value);

fn message(role: Role, content: Value) -> Entry {
    (Some(role), content)
}

/// Contexte relu d'une base en mémoire où `entries` ont été enregistrées dans l'ordre.
fn context_of(entries: &[Entry]) -> RequestContext {
    let mut store = ProfileStore::open_in_memory().expect("stockage en mémoire");
    let configuration = Configuration {
        system: r#""Tu es NEXUS.""#.to_owned(),
        tools: "[]".to_owned(),
    };
    let conversation = store
        .open_conversation(&configuration, Timestamp::UNIX_EPOCH)
        .expect("conversation ouverte");
    for (role, content) in entries {
        let Some(role) = role else {
            let compaction = NewCompaction {
                body: json!({ "role": "assistant", "content": content }).to_string(),
                search_text: String::new(),
                first_kept: None,
            };
            store
                .append_compaction(conversation, &compaction, Timestamp::UNIX_EPOCH)
                .expect("résumé ajouté");
            continue;
        };
        let name = match role {
            Role::User => "user",
            Role::Assistant => "assistant",
            Role::System => "system",
        };
        let stored = NewMessage {
            role: *role,
            body: json!({ "role": name, "content": content }).to_string(),
            search_text: String::new(),
        };
        store
            .append_message(conversation, &stored, Timestamp::UNIX_EPOCH)
            .expect("message ajouté");
    }
    store.request_context(conversation).expect("contexte lu")
}

/// Tour complet : question, date, réponse.
fn turn() -> Vec<Entry> {
    vec![
        message(Role::User, json!("Bonjour")),
        message(Role::System, json!("Date : lundi")),
        message(
            Role::Assistant,
            json!([{ "type": "text", "text": "Salut" }]),
        ),
    ]
}

fn turns(count: usize) -> Vec<Entry> {
    (0..count).flat_map(|_| turn()).collect()
}

/// Tour qui s'arrête sur les résultats d'un appel d'outil, sans réponse finale.
fn tool_turn() -> Vec<Entry> {
    vec![
        message(Role::User, json!("Quelle heure ?")),
        message(Role::System, json!("Date : lundi")),
        message(
            Role::Assistant,
            json!([{ "type": "tool_use", "id": "toolu_1", "name": "horloge", "input": {} }]),
        ),
        message(
            Role::User,
            json!([{ "type": "tool_result", "tool_use_id": "toolu_1", "content": "midi" }]),
        ),
    ]
}

/// Coupure attendue avant le message d'index `index` du contexte.
fn keep_from(context: &RequestContext, index: usize) -> Cut {
    Cut::Keep {
        summarized: index,
        first_kept: context.messages[index].seq,
    }
}

#[test]
fn should_sum_every_count_when_measuring_context() {
    // Arrange
    let usage: BetaUsage = serde_json::from_value(json!({
        "input_tokens": 10, "output_tokens": 5,
        "cache_creation_input_tokens": 100, "cache_read_input_tokens": 1_000,
    }))
    .expect("usage valide");

    // Act
    let tokens = context_tokens(&usage);

    // Assert
    assert_eq!(tokens, 1_115);
}

#[test]
fn should_stay_under_threshold_when_reply_is_ordinary() {
    // Arrange
    let message = reply("Bonjour", "end_turn");

    // Act
    let tokens = context_tokens(&message.usage);

    // Assert
    assert!(tokens < COMPACT_AT_INPUT_TOKENS);
}

#[test]
fn should_keep_last_two_turns_when_cut_is_allowed() {
    // Arrange
    let context = context_of(&turns(4));

    // Act
    let cut = cut_point(&context.messages, 2);

    // Assert
    assert_eq!(cut, keep_from(&context, 6));
}

#[test]
fn should_keep_one_turn_when_earlier_cut_follows_tool_results() {
    // Arrange
    let mut entries = turns(1);
    entries.extend(tool_turn());
    entries.extend(turn());
    let context = context_of(&entries);

    // Act
    let cut = cut_point(&context.messages, 2);

    // Assert
    assert_eq!(cut, keep_from(&context, 3));
}

#[test]
fn should_compact_fully_when_no_turn_can_be_kept() {
    // Arrange
    let mut entries = tool_turn();
    entries.extend(tool_turn());
    let context = context_of(&entries);

    // Act
    let cut = cut_point(&context.messages, 2);

    // Assert
    assert_eq!(cut, Cut::Full);
}

#[test]
fn should_compact_fully_when_conversation_has_one_turn() {
    // Arrange
    let context = context_of(&turns(1));

    // Act
    let cut = cut_point(&context.messages, 2);

    // Assert
    assert_eq!(cut, Cut::Full);
}

#[test]
fn should_not_cut_before_previous_summary_when_it_precedes_turn() {
    // Arrange
    let mut entries = vec![(None, json!([{ "type": "compaction", "content": "résumé" }]))];
    entries.extend(turn());
    let context = context_of(&entries);

    // Act
    let cut = cut_point(&context.messages, 1);

    // Assert
    assert_eq!(cut, Cut::Full);
}

fn compaction_json(context: &RequestContext, summarized: usize) -> Value {
    let params = build_compaction_request(context, summarized).expect("requête construite");
    serde_json::to_value(&params).expect("JSON")
}

#[test]
fn should_send_only_summarized_messages_when_building_compaction() {
    // Arrange
    let context = context_of(&turns(3));

    // Act
    let json = compaction_json(&context, 3);

    // Assert
    assert_eq!(json["messages"].as_array().map(Vec::len), Some(3));
}

#[test]
fn should_send_french_instructions_when_building_compaction() {
    // Arrange
    let context = context_of(&turns(2));

    // Act
    let json = compaction_json(&context, 3);

    // Assert
    let instructions = json["compaction"]["instructions"]
        .as_str()
        .unwrap_or_default();
    assert!(instructions.starts_with("Résume en français"));
}

#[test]
fn should_omit_fallbacks_when_building_compaction() {
    // Arrange
    let context = context_of(&turns(2));

    // Act
    let json = compaction_json(&context, 3);

    // Assert
    assert!(json.get("fallbacks").is_none());
}

#[test]
fn should_keep_frozen_system_when_building_compaction() {
    // Arrange
    let context = context_of(&turns(2));

    // Act
    let json = compaction_json(&context, 3);

    // Assert
    assert_eq!(json["system"], "Tu es NEXUS.");
}

#[test]
fn should_fail_when_cut_is_beyond_context() {
    // Arrange
    let context = context_of(&turns(1));

    // Act
    let result = build_compaction_request(&context, 9);

    // Assert
    assert!(result.is_err());
}

#[test]
fn should_return_summary_when_reply_compacted() {
    // Arrange
    let message = compaction_reply("La famille prépare un voyage.");

    // Act
    let compaction = summary(&message, None)
        .expect("résumé lu")
        .expect("résumé présent");

    // Assert
    assert_eq!(compaction.search_text, "La famille prépare un voyage.");
}

#[test]
fn should_store_compaction_block_when_reply_compacted() {
    // Arrange
    let message = compaction_reply("Résumé");

    // Act
    let compaction = summary(&message, None)
        .expect("résumé lu")
        .expect("résumé présent");

    // Assert
    let body: Value = serde_json::from_str(&compaction.body).expect("JSON");
    assert_eq!(body["content"][0]["type"], "compaction");
}

#[test]
fn should_return_none_when_reply_stopped_without_summary() {
    // Arrange
    let message = reply("", "refusal");

    // Act
    let compaction = summary(&message, None).expect("réponse lue");

    // Assert
    assert!(compaction.is_none());
}

#[test]
fn should_keep_two_turns_after_previous_summary_when_compacting_again() {
    // Arrange
    let mut entries = vec![(None, json!([{ "type": "compaction", "content": "résumé" }]))];
    entries.extend(turns(3));
    let context = context_of(&entries);

    // Act
    let cut = cut_point(&context.messages, 2);

    // Assert
    assert_eq!(cut, keep_from(&context, 4));
}

#[test]
fn should_fail_when_nothing_would_be_summarized() {
    // Arrange
    let context = context_of(&turns(1));

    // Act
    let result = build_compaction_request(&context, 0);

    // Assert
    assert!(result.is_err());
}
