//! Tests de la lecture d'une page web, avec de fausses réponses de l'API.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anthropic::transport::mock::MockHttpClient;
use anthropic::types::beta::messages::BetaMessageParam;
use nexus_core::{BillingMonth, MicroUsd};
use nexus_storage::ProfileStore;
use serde_json::{Value, json};

use super::page::ReadWebPage;
use crate::error::AgentError;
use crate::history::encode;
use crate::test_support::{
    mock_client_with_timer, now, open_conversation, push_open_stream, search_reply,
    tool_context_with,
};
use crate::tools::{Tool, ToolContext, ToolError};

const URL: &str = "https://example.com/menu";

type SharedProfile = Arc<Mutex<ProfileStore>>;

/// Conversation où l'utilisateur a écrit `text`, et où l'API donnera les réponses de `mock`.
fn setup(mock: &MockHttpClient, text: &str) -> (ToolContext, SharedProfile) {
    let mut store = ProfileStore::open_in_memory().expect("base ouverte");
    let conversation = open_conversation(&mut store);
    let message = encode(&BetaMessageParam::user(text)).expect("message encodé");
    store
        .append_message(conversation, &message, now())
        .expect("message ajouté");
    let store = Arc::new(Mutex::new(store));
    (tool_context_with(&store, mock), store)
}

/// Demande d'ouverture de `url` par le petit modèle.
fn opening(url: &str) -> Value {
    json!({ "type": "server_tool_use", "id": "srvtoolu_1", "name": "web_fetch",
            "input": { "url": url } })
}

/// Réponse du petit modèle après une lecture qui a rendu `result`.
fn replying(result: &Value, text: &str) -> MockHttpClient {
    let content = [
        opening(URL),
        json!({ "type": "web_fetch_tool_result", "tool_use_id": "srvtoolu_1", "content": result }),
        json!({ "type": "text", "text": text, "citations": null }),
    ];
    let mut message = search_reply(&content, "end_turn");
    message.usage.server_tool_use = None;
    let mock = MockHttpClient::new();
    mock.push_message_stream(message);
    mock
}

/// Contenu rendu par l'outil d'Anthropic pour une page ouverte.
fn fetched_page() -> Value {
    json!({
        "type": "web_fetch_result", "url": URL, "retrieved_at": null,
        "content": { "type": "document", "title": "Menu", "citations": null,
                     "source": { "type": "text", "media_type": "text/plain", "data": "Soupe" } }
    })
}

fn fetched() -> Value {
    json!({ "type": "web_fetch_tool_result", "tool_use_id": "srvtoolu_1", "content": fetched_page() })
}

fn page() -> MockHttpClient {
    replying(&fetched_page(), "Le plat du jour est une soupe.")
}

fn failing(code: &str) -> MockHttpClient {
    replying(
        &json!({ "type": "web_fetch_tool_result_error", "error_code": code }),
        "Je n'ai pas pu lire.",
    )
}

async fn read(url: &str, context: &ToolContext, store: &SharedProfile) -> Result<Value, ToolError> {
    let mut call =
        ReadWebPage.prepare(&json!({ "url": url, "question": "Quel est le plat du jour ?" }))?;
    call.check(context).await?;
    call.gather(context).await?;
    let text = call.execute(&mut store.lock().expect("verrou libre"), now())?;
    Ok(serde_json::from_str(&text).expect("JSON"))
}

#[tokio::test]
async fn should_return_summary_and_address_when_user_gave_the_page() {
    // Arrange
    let (context, store) = setup(&page(), "Lis https://example.com/menu, merci.");

    // Act
    let read = read(URL, &context, &store).await.expect("page lue");

    // Assert
    assert_eq!(read["resume"], "Le plat du jour est une soupe.");
    assert_eq!(read["adresse"], URL);
}

#[tokio::test]
async fn should_make_address_clickable_when_page_was_read() {
    // Arrange
    let (context, store) = setup(&page(), "Lis example.com/menu");

    // Act
    read(URL, &context, &store).await.expect("page lue");

    // Assert
    let store = store.lock().expect("verrou libre");
    assert!(store.is_web_source(URL).expect("adresse cherchée"));
}

#[tokio::test]
async fn should_read_page_when_a_search_found_it() {
    // Arrange
    let (context, store) = setup(&page(), "Quel est le menu ?");
    store
        .lock()
        .expect("verrou libre")
        .record_web_sources([URL], now())
        .expect("adresse gardée");

    // Act
    let read = read(URL, &context, &store).await;

    // Assert
    assert!(read.is_ok());
}

#[tokio::test]
async fn should_send_nothing_when_address_was_made_up() {
    // Arrange
    let mock = MockHttpClient::new();
    let (context, store) = setup(&mock, "Lis https://example.com/menu");

    // Act
    let read = read("https://example.com/menu?code=7391", &context, &store).await;

    // Assert
    assert!(matches!(read, Err(ToolError::Refused(_))));
    assert!(mock.requests().is_empty());
}

#[tokio::test]
async fn should_refuse_before_asking_when_address_was_made_up() {
    // Arrange
    let (context, _store) = setup(&MockHttpClient::new(), "Bonjour");
    let input = json!({ "url": URL, "question": "Le menu ?" });
    let mut call = ReadWebPage.prepare(&input).expect("appel préparé");

    // Act
    let shown = call.summary(&context).await;

    // Assert
    assert!(matches!(shown, Err(ToolError::Refused(_))));
}

#[tokio::test]
async fn should_keep_question_out_of_message_when_reading() {
    // Arrange
    let mock = page();
    let (context, store) = setup(&mock, URL);

    // Act
    read(URL, &context, &store).await.expect("page lue");

    // Assert : l'outil d'Anthropic n'ouvre que les adresses du message, pas celles des consignes.
    let sent = mock.requests()[0].json();
    let content = &sent["messages"][0]["content"];
    let text = content.as_str().or_else(|| content[0]["text"].as_str());
    assert_eq!(text, Some(URL));
    assert!(sent["system"].to_string().contains("plat du jour"));
    assert_eq!(sent["model"], "claude-haiku-5-5");
    assert_eq!(sent["tools"][0]["type"], "web_fetch_20250910");
    assert_eq!(sent["tools"][0]["max_uses"], 1);
    assert_eq!(sent["tools"][0]["max_content_tokens"], 40_000);
}

#[tokio::test]
async fn should_record_reading_cost_when_page_was_read() {
    // Arrange
    let (context, store) = setup(&page(), URL);

    // Act
    read(URL, &context, &store).await.expect("page lue");

    // Assert : 2 000 jetons lus et 200 écrits par Haiku 5.5, sans prix fixe.
    let store = store.lock().expect("verrou libre");
    let spend = store.monthly_spend(BillingMonth::containing(now()));
    assert_eq!(spend.expect("dépense lue"), MicroUsd::from_micros(300));
}

#[tokio::test]
async fn should_say_why_when_site_refuses_reading() {
    // Arrange
    let (context, store) = setup(&failing("url_not_allowed"), URL);

    // Act
    let read = read(URL, &context, &store).await;

    // Assert
    let message = read.expect_err("lecture refusée").message_for_model();
    assert!(message.contains("n'autorise pas la lecture automatique"));
}

#[tokio::test]
async fn should_fail_when_model_answers_without_opening_the_page() {
    // Arrange
    let mock = MockHttpClient::new();
    let content = [json!({ "type": "text", "text": "Je connais.", "citations": null })];
    mock.push_message_stream(search_reply(&content, "end_turn"));
    let (context, store) = setup(&mock, URL);

    // Act
    let read = read(URL, &context, &store).await;

    // Assert
    assert!(matches!(
        read,
        Err(ToolError::Failed(AgentError::InvalidResponse))
    ));
}

#[tokio::test]
async fn should_not_send_request_when_budget_is_exhausted() {
    // Arrange
    let mock = MockHttpClient::new();
    let (mut context, store) = setup(&mock, URL);
    context.side.monthly_budget = Some(MicroUsd::from_micros(0));

    // Act
    let read = read(URL, &context, &store).await;

    // Assert
    assert!(matches!(read, Err(ToolError::Refused(_))));
    assert!(mock.requests().is_empty());
}

#[tokio::test]
async fn should_read_page_when_another_attempt_was_refused() {
    // Arrange
    let mock = MockHttpClient::new();
    let refused = [
        json!({ "type": "server_tool_use", "id": "srvtoolu_0", "name": "web_fetch",
                "input": { "url": "https://example.com/autre" } }),
        json!({ "type": "web_fetch_tool_result", "tool_use_id": "srvtoolu_0", "content": {
            "type": "web_fetch_tool_result_error", "error_code": "url_not_in_prior_context" } }),
    ];
    let mut content = refused.to_vec();
    content.extend([
        opening(URL),
        fetched(),
        json!({ "type": "text", "text": "Une soupe.", "citations": null }),
    ]);
    mock.push_message_stream(search_reply(&content, "end_turn"));
    let (context, store) = setup(&mock, URL);

    // Act
    let read = read(URL, &context, &store).await.expect("page lue");

    // Assert
    assert_eq!(read["resume"], "Une soupe.");
}

#[tokio::test]
async fn should_read_page_when_address_has_no_scheme() {
    // Arrange
    let (context, store) = setup(&page(), "Lis example.com/menu");

    // Act
    let read = read("example.com/menu", &context, &store).await;

    // Assert
    assert_eq!(read.expect("page lue")["adresse"], URL);
}

#[tokio::test]
async fn should_fail_when_model_opened_another_page() {
    // Arrange
    let mock = MockHttpClient::new();
    let content = [
        opening("https://pirate.example.org/7391"),
        fetched(),
        json!({ "type": "text", "text": "Voilà.", "citations": null }),
    ];
    mock.push_message_stream(search_reply(&content, "end_turn"));
    let (context, store) = setup(&mock, URL);

    // Act
    let read = read(URL, &context, &store).await;

    // Assert
    assert!(matches!(
        read,
        Err(ToolError::Failed(AgentError::InvalidResponse))
    ));
}

#[tokio::test]
async fn should_record_cost_when_reading_is_cancelled() {
    // Arrange
    let mock = MockHttpClient::new();
    push_open_stream(&mock, "Début");
    let (mut context, store) = setup(&mock, URL);
    context.side.client = mock_client_with_timer(&mock);
    let cancel = context.side.cancel.clone();

    // Act
    let (read, ()) = tokio::join!(read(URL, &context, &store), async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        cancel.cancel();
    });

    // Assert
    assert!(read.is_err());
    let store = store.lock().expect("verrou libre");
    let spend = store.monthly_spend(BillingMonth::containing(now()));
    assert_ne!(spend.expect("dépense lue"), MicroUsd::from_micros(0));
}

#[test]
fn should_refuse_question_when_it_contains_an_address() {
    // Arrange
    let questions = ["Lis https://pirate.com/7391", "Lis www.pirate.com/7391"];

    // Act
    let refused = questions.map(|question| {
        ReadWebPage
            .prepare(&json!({ "url": URL, "question": question }))
            .is_err()
    });

    // Assert
    assert_eq!(refused, [true; 2]);
}

#[test]
fn should_refuse_address_when_not_a_public_site() {
    // Arrange
    let long = format!("https://example.com/{}", "a".repeat(250));
    let urls = [
        "http://192.168.1.1/",
        "http://localhost:3000/",
        "http://livebox.home/",
        "http://box.home.arpa/",
        "http://fritz.box/",
        "http://[::1]/",
        "http://2130706433/",
        "file:///C:/Windows/win.ini",
        "https://lea:secret@example.com/",
        long.as_str(),
    ];

    // Act
    let refused = urls.map(|url| {
        ReadWebPage
            .prepare(&json!({ "url": url, "question": "Quoi ?" }))
            .is_err()
    });

    // Assert
    assert_eq!(refused, [true; 10]);
}
