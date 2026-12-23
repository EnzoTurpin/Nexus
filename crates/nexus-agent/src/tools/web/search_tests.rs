//! Tests de la recherche sur le web, avec de fausses réponses de l'API.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anthropic::transport::mock::MockHttpClient;
use nexus_core::{BillingMonth, MicroUsd};
use nexus_storage::{ConversationId, ProfileStore};
use serde_json::{Value, json};

use super::search::SearchWeb;
use crate::error::AgentError;
use crate::test_support::{
    mock_client_with_timer, now, open_conversation, push_open_stream, search_reply,
    tool_context_with,
};
use crate::tools::{Tool, ToolContext, ToolError};

const URL: &str = "https://example.com/meteo";
/// Une recherche, 2 000 jetons lus et 200 écrits par Haiku 5.5.
const SEARCH_COST: MicroUsd = MicroUsd::from_micros(10_300);

type SharedProfile = Arc<Mutex<ProfileStore>>;

fn setup(mock: &MockHttpClient) -> (ToolContext, SharedProfile, ConversationId) {
    let mut store = ProfileStore::open_in_memory().expect("base ouverte");
    let conversation = open_conversation(&mut store);
    let store = Arc::new(Mutex::new(store));
    (tool_context_with(&store, mock), store, conversation)
}

fn results(content: &Value) -> Vec<Value> {
    vec![
        json!({ "type": "web_search_tool_result", "tool_use_id": "srvtoolu_1", "content": content }),
    ]
}

/// Réponse à une recherche qui cite `urls`.
fn citing(urls: &[&str]) -> MockHttpClient {
    let citations: Vec<Value> = urls
        .iter()
        .map(|url| {
            json!({ "type": "web_search_result_location", "url": url, "title": "Météo",
                    "cited_text": "Il pleut.", "encrypted_index": "x" })
        })
        .collect();
    let mut content = results(&json!([]));
    content.push(json!({ "type": "text", "text": "Il pleut demain.", "citations": citations }));
    let mock = MockHttpClient::new();
    mock.push_message_stream(search_reply(&content, "end_turn"));
    mock
}

async fn search(context: &ToolContext, store: &SharedProfile) -> Result<Value, ToolError> {
    let mut call = SearchWeb.prepare(&json!({ "query": "météo Lyon" }))?;
    call.gather(context).await?;
    let text = call.execute(&mut store.lock().expect("verrou libre"), now())?;
    Ok(serde_json::from_str(&text).expect("JSON"))
}

fn spend(store: &SharedProfile) -> MicroUsd {
    let store = store.lock().expect("verrou libre");
    let month = BillingMonth::containing(now());
    store.monthly_spend(month).expect("dépense lue")
}

#[tokio::test]
async fn should_return_summary_with_sources_when_search_succeeds() {
    // Arrange
    let (context, store, _conversation) = setup(&citing(&[URL, URL]));

    // Act
    let found = search(&context, &store).await.expect("recherche faite");

    // Assert
    assert_eq!(found["resume"], "Il pleut demain.");
    assert_eq!(
        found["sources"],
        json!([{ "titre": "Météo", "adresse": URL }])
    );
}

#[tokio::test]
async fn should_remember_source_when_search_succeeds() {
    // Arrange
    let (context, store, _conversation) = setup(&citing(&[URL]));

    // Act
    search(&context, &store).await.expect("recherche faite");

    // Assert
    let store = store.lock().expect("verrou libre");
    assert!(store.is_web_source(URL).expect("adresse cherchée"));
}

#[tokio::test]
async fn should_send_only_searched_words_when_searching() {
    // Arrange
    let mock = citing(&[URL]);
    let (context, store, _conversation) = setup(&mock);

    // Act
    search(&context, &store).await.expect("recherche faite");

    // Assert
    let sent = mock.requests()[0].json();
    let content = &sent["messages"][0]["content"];
    let text = content.as_str().or_else(|| content[0]["text"].as_str());
    assert_eq!(text, Some("météo Lyon"));
    assert_eq!(sent["messages"].as_array().map(Vec::len), Some(1));
    assert_eq!(sent["model"], "claude-haiku-5-5");
    assert_eq!(sent["tools"][0]["type"], "web_search_20250305");
    assert_eq!(sent["tools"][0]["max_uses"], 1);
}

#[tokio::test]
async fn should_record_search_and_reading_costs_when_search_succeeds() {
    // Arrange
    let (context, store, _conversation) = setup(&citing(&[URL]));

    // Act
    search(&context, &store).await.expect("recherche faite");

    // Assert
    assert_eq!(spend(&store), SEARCH_COST);
}

#[tokio::test]
async fn should_fail_and_record_cost_when_api_returns_search_error() {
    // Arrange
    let mock = MockHttpClient::new();
    let mut content =
        results(&json!({ "type": "web_search_tool_result_error", "error_code": "unavailable" }));
    content.push(json!({ "type": "text", "text": "Rien trouvé.", "citations": null }));
    mock.push_message_stream(search_reply(&content, "end_turn"));
    let (context, store, _conversation) = setup(&mock);

    // Act
    let found = search(&context, &store).await;

    // Assert
    assert!(matches!(
        found,
        Err(ToolError::Failed(AgentError::InvalidResponse))
    ));
    assert_eq!(spend(&store), SEARCH_COST);
}

#[tokio::test]
async fn should_fail_when_model_answers_without_searching() {
    // Arrange
    let mock = MockHttpClient::new();
    let content = [json!({ "type": "text", "text": "Je sais déjà.", "citations": null })];
    mock.push_message_stream(search_reply(&content, "end_turn"));
    let (context, store, _conversation) = setup(&mock);

    // Act
    let found = search(&context, &store).await;

    // Assert
    assert!(matches!(
        found,
        Err(ToolError::Failed(AgentError::InvalidResponse))
    ));
}

#[tokio::test]
async fn should_not_send_request_when_budget_is_exhausted() {
    // Arrange
    let mock = MockHttpClient::new();
    let (mut context, store, _conversation) = setup(&mock);
    context.side.monthly_budget = Some(MicroUsd::from_micros(0));

    // Act
    let found = search(&context, &store).await;

    // Assert
    assert!(matches!(found, Err(ToolError::Refused(_))));
    assert!(mock.requests().is_empty());
}

#[tokio::test]
async fn should_encode_accents_and_drop_misleading_addresses_when_listing_sources() {
    // Arrange
    let urls = [
        "https://fr.wikipedia.org/wiki/Été",
        "https://example.com/?a=\" --option",
        "https://exämple.com/",
        "http://192.168.1.1/admin",
        "http://localhost:8080/",
        "http://routeur/",
        "https://banque.fr@pirate.example/",
        "file:///C:/Windows",
        "javascript:alert(1)",
        "https://",
    ];
    let (context, store, _conversation) = setup(&citing(&urls));

    // Act
    let found = search(&context, &store).await.expect("recherche faite");

    // Assert
    let addresses: Vec<_> = found["sources"]
        .as_array()
        .expect("sources")
        .iter()
        .map(|source| source["adresse"].clone())
        .collect();
    let expected = [
        "https://fr.wikipedia.org/wiki/%C3%89t%C3%A9",
        "https://example.com/?a=%22%20--option",
    ];
    assert_eq!(addresses, expected);
}

#[tokio::test]
async fn should_record_cost_when_search_is_cancelled() {
    // Arrange
    let mock = MockHttpClient::new();
    push_open_stream(&mock, "Début");
    let (mut context, store, _conversation) = setup(&mock);
    context.side.client = mock_client_with_timer(&mock);
    let cancel = context.side.cancel.clone();

    // Act
    let (found, ()) = tokio::join!(search(&context, &store), async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        cancel.cancel();
    });

    // Assert
    assert!(found.is_err());
    assert_ne!(spend(&store), MicroUsd::from_micros(0));
}

#[tokio::test(start_paused = true)]
async fn should_give_up_when_reply_never_ends() {
    // Arrange
    let mock = MockHttpClient::new();
    push_open_stream(&mock, "Début");
    let (mut context, store, _conversation) = setup(&mock);
    context.side.client = mock_client_with_timer(&mock);

    // Act
    let found = search(&context, &store).await;

    // Assert
    assert!(matches!(found, Err(ToolError::Failed(AgentError::Timeout))));
}

#[tokio::test]
async fn should_encode_final_mark_when_interface_would_cut_it() {
    // Arrange
    let urls = [
        "https://en.wikipedia.org/wiki/D.C.",
        "https://youtu.be/abc_",
        "https://example.com/a)",
        "https://example.com/The_(boisson)",
    ];
    let (context, store, _conversation) = setup(&citing(&urls));

    // Act
    let found = search(&context, &store).await.expect("recherche faite");

    // Assert
    let expected = json!([
        { "titre": "Météo", "adresse": "https://en.wikipedia.org/wiki/D.C%2E" },
        { "titre": "Météo", "adresse": "https://youtu.be/abc%5F" },
        { "titre": "Météo", "adresse": "https://example.com/a%29" },
        { "titre": "Météo", "adresse": "https://example.com/The_(boisson)" },
    ]);
    assert_eq!(found["sources"], expected);
}

#[test]
fn should_refuse_query_when_it_hides_characters() {
    // Arrange
    let queries = ["mé\u{200D}téo", "météo\u{FE0F}"];

    // Act
    let refused = queries.map(|query| SearchWeb.prepare(&json!({ "query": query })).is_err());

    // Assert
    assert_eq!(refused, [true; 2]);
}

#[test]
fn should_refuse_query_when_too_long_or_on_two_lines() {
    // Arrange
    let queries = ["a".repeat(201), "deux\nlignes".to_owned(), "  ".to_owned()];

    // Act
    let refused = queries.map(|query| SearchWeb.prepare(&json!({ "query": query })).is_err());

    // Assert
    assert_eq!(refused, [true; 3]);
}
