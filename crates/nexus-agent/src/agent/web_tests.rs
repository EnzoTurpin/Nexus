//! Tests du web dans la boucle d'outils : quand NEXUS demande, et ce qu'il retient (ADR-0019).

use std::sync::{Arc, Mutex};

use anthropic::transport::mock::MockHttpClient;
use nexus_core::{Autonomy, Capability, CapabilitySet, Decision};
use nexus_storage::{ActionOutcome, OutsideContent, ProfileStore, UserResponse};
use serde_json::{Value, json};

use super::Agent;
use super::files_tests::{agent, allow, free, last_outcome, read_call, remember_call};
use super::test_helpers::{approving, audit_records, calling, send_with, sent_results};
use crate::confirmation::ConfirmationAnswer;
use crate::settings::TurnSettings;
use crate::test_support::{FakeConfirmer, reply, search_reply};
use crate::tools::test_files::FakeFiles;

const URL: &str = "https://example.com/a";

pub(super) fn settings(autonomy: Autonomy) -> TurnSettings {
    TurnSettings {
        autonomy,
        capabilities: free().capabilities.with(Capability::Web),
        ..free()
    }
}

/// Recherche demandée par Claude.
fn search_call() -> (&'static str, Value) {
    ("search_web", json!({ "query": "prix du thé" }))
}

/// Lecture de la page `url` demandée par Claude.
fn page_call(url: &str) -> (&'static str, Value) {
    (
        "read_web_page",
        json!({ "url": url, "question": "Quel prix ?" }),
    )
}

fn push_page(mock: &MockHttpClient) {
    let content = [
        json!({ "type": "server_tool_use", "id": "srvtoolu_1", "name": "web_fetch",
                "input": { "url": URL } }),
        json!({ "type": "web_fetch_tool_result", "tool_use_id": "srvtoolu_1", "content": {
            "type": "web_fetch_result", "url": URL, "retrieved_at": null, "content": {
                "type": "document", "title": null, "citations": null,
                "source": { "type": "text", "media_type": "text/plain", "data": "3 €" } } } }),
        json!({ "type": "text", "text": "Trois euros.", "citations": null }),
    ];
    mock.push_message_stream(search_reply(&content, "end_turn"));
}

fn push_call(mock: &MockHttpClient, (name, input): (&str, Value)) {
    mock.push_message_stream(calling(&[("toolu_1", name, input)], "tool_use"));
}

/// Demande d'une recherche, puis sa réponse.
pub(super) fn push_search(mock: &MockHttpClient) {
    push_call(mock, search_call());
    push_found(mock);
}

fn push_found(mock: &MockHttpClient) {
    let content = [
        json!({ "type": "web_search_tool_result", "tool_use_id": "srvtoolu_1", "content": [] }),
        json!({ "type": "text", "text": "Trois euros.", "citations": [
            { "type": "web_search_result_location", "url": URL, "title": "Thé",
              "cited_text": "3 €", "encrypted_index": "x" }] }),
    ];
    mock.push_message_stream(search_reply(&content, "end_turn"));
}

fn push_end(mock: &MockHttpClient) {
    mock.push_message_stream(reply("Voilà.", "end_turn"));
}

fn web_agent(
    mock: &MockHttpClient,
    confirmer: &Arc<FakeConfirmer>,
) -> (Agent, Arc<Mutex<ProfileStore>>) {
    let (agent, store) = agent(mock, FakeFiles::reading("texte"), confirmer);
    allow(&store, r"C:\Users\melvyn\Documents");
    (agent, store)
}

fn asked(confirmer: &FakeConfirmer) -> Vec<(&'static str, String)> {
    let requests = confirmer.requests();
    let texts = requests.into_iter().map(|r| (r.tool, r.text.detail));
    texts.collect()
}

#[tokio::test]
async fn should_search_without_asking_when_nothing_was_read() {
    // Arrange
    let mock = MockHttpClient::new();
    push_search(&mock);
    push_end(&mock);
    let confirmer = approving();
    let (mut agent, store) = web_agent(&mock, &confirmer);

    // Act
    let sent = send_with(&mut agent, &settings(Autonomy::Cautious)).await;

    // Assert
    sent.expect("tour terminé");
    assert!(confirmer.requests().is_empty());
    assert_eq!(last_outcome(&store), ActionOutcome::Succeeded);
}

#[tokio::test]
async fn should_mark_conversation_with_web_when_search_succeeded() {
    // Arrange
    let mock = MockHttpClient::new();
    push_search(&mock);
    push_end(&mock);
    let (mut agent, store) = web_agent(&mock, &approving());

    // Act
    let sent = send_with(&mut agent, &settings(Autonomy::Free)).await;

    // Assert
    sent.expect("tour terminé");
    let store = store.lock().expect("verrou libre");
    let open = store.current_conversation().expect("conversation lue");
    let content = store.outside_content(open.expect("conversation ouverte"));
    let expected = OutsideContent {
        web: true,
        ..OutsideContent::default()
    };
    assert_eq!(content.expect("marque lue"), expected);
}

#[tokio::test]
async fn should_show_exact_words_before_searching_when_file_was_read_in_free_mode() {
    // Arrange
    let mock = MockHttpClient::new();
    push_call(&mock, read_call(1));
    push_search(&mock);
    push_end(&mock);
    let confirmer = approving();
    let (mut agent, store) = web_agent(&mock, &confirmer);

    // Act
    let sent = send_with(&mut agent, &settings(Autonomy::Free)).await;

    // Assert
    sent.expect("tour terminé");
    assert_eq!(
        asked(&confirmer),
        [("search_web", "prix du thé".to_owned())]
    );
    let decisions: Vec<_> = audit_records(&store).iter().map(|r| r.decision).collect();
    // La recherche laisse deux entrées : l'intention, puis l'issue.
    assert_eq!(
        decisions,
        [Decision::Allow, Decision::Confirm, Decision::Confirm]
    );
}

#[tokio::test]
async fn should_show_address_before_reading_page_when_file_was_read_in_free_mode() {
    // Arrange : une recherche trouve l'adresse, puis un fichier est lu, puis la page est demandée.
    let mock = MockHttpClient::new();
    push_search(&mock);
    push_call(&mock, read_call(1));
    push_call(&mock, page_call(URL));
    push_page(&mock);
    push_end(&mock);
    let confirmer = approving();
    let (mut agent, store) = web_agent(&mock, &confirmer);

    // Act
    let sent = send_with(&mut agent, &settings(Autonomy::Free)).await;

    // Assert
    sent.expect("tour terminé");
    assert_eq!(asked(&confirmer), [("read_web_page", URL.to_owned())]);
    assert_eq!(last_outcome(&store), ActionOutcome::Succeeded);
}

#[tokio::test]
async fn should_not_ask_when_page_address_was_made_up_after_a_reading() {
    // Arrange
    let mock = MockHttpClient::new();
    push_call(&mock, read_call(1));
    push_call(&mock, page_call("https://example.com/a?code=7391"));
    push_end(&mock);
    let confirmer = approving();
    let (mut agent, _store) = web_agent(&mock, &confirmer);

    // Act
    let sent = send_with(&mut agent, &settings(Autonomy::Free)).await;

    // Assert
    sent.expect("tour terminé");
    assert!(confirmer.requests().is_empty());
    let refusal = sent_results(&mock, 2).remove(0).to_string();
    assert!(refusal.contains("ni écrite par l'utilisateur"));
}

#[tokio::test]
async fn should_audit_page_as_not_run_when_made_up_address_never_left() {
    // Arrange
    let mock = MockHttpClient::new();
    push_call(&mock, page_call("https://example.com/a?code=7391"));
    push_end(&mock);
    let (mut agent, store) = web_agent(&mock, &approving());

    // Act
    let sent = send_with(&mut agent, &settings(Autonomy::Free)).await;

    // Assert
    sent.expect("tour terminé");
    let outcomes: Vec<_> = audit_records(&store).iter().map(|r| r.outcome).collect();
    assert_eq!(outcomes, [ActionOutcome::NotRun]);
}

#[tokio::test]
async fn should_ask_for_each_page_when_a_file_was_read() {
    // Arrange
    let mock = MockHttpClient::new();
    push_search(&mock);
    push_call(&mock, read_call(1));
    for _ in 0..2 {
        push_call(&mock, page_call(URL));
        push_page(&mock);
    }
    push_end(&mock);
    let confirmer = approving();
    let (mut agent, _store) = web_agent(&mock, &confirmer);

    // Act
    let sent = send_with(&mut agent, &settings(Autonomy::Free)).await;

    // Assert
    sent.expect("tour terminé");
    assert_eq!(confirmer.requests().len(), 2);
}

#[tokio::test]
async fn should_ask_for_each_search_when_file_was_read_in_previous_message() {
    // Arrange
    let mock = MockHttpClient::new();
    push_call(&mock, read_call(1));
    push_end(&mock);
    push_search(&mock);
    push_search(&mock);
    push_end(&mock);
    let confirmer = approving();
    let (mut agent, _store) = web_agent(&mock, &confirmer);
    let settings = settings(Autonomy::Cautious);
    send_with(&mut agent, &settings)
        .await
        .expect("premier tour");

    // Act
    send_with(&mut agent, &settings).await.expect("second tour");

    // Assert
    assert_eq!(confirmer.requests().len(), 2);
}

#[tokio::test]
async fn should_not_search_when_user_refuses_after_a_reading() {
    // Arrange
    let mock = MockHttpClient::new();
    push_call(&mock, read_call(1));
    push_call(&mock, search_call());
    push_end(&mock);
    let confirmer = Arc::new(FakeConfirmer::answering(ConfirmationAnswer::Rejected));
    let (mut agent, _store) = web_agent(&mock, &confirmer);

    // Act
    let sent = send_with(&mut agent, &settings(Autonomy::Free)).await;

    // Assert : trois requêtes de la conversation, aucune pour la recherche.
    sent.expect("tour terminé");
    let models: Vec<Value> = mock
        .requests()
        .iter()
        .map(|r| r.json()["model"].clone())
        .collect();
    assert_eq!(models, ["claude-opus-5-5"; 3]);
}

#[tokio::test]
async fn should_ask_before_acting_but_not_before_searching_when_web_was_read_in_free_mode() {
    // Arrange
    let mock = MockHttpClient::new();
    push_search(&mock);
    push_search(&mock);
    push_call(&mock, remember_call());
    push_end(&mock);
    let confirmer = approving();
    let (mut agent, _store) = web_agent(&mock, &confirmer);

    // Act
    let sent = send_with(&mut agent, &settings(Autonomy::Free)).await;

    // Assert
    sent.expect("tour terminé");
    let tools: Vec<_> = asked(&confirmer)
        .into_iter()
        .map(|(tool, _)| tool)
        .collect();
    assert_eq!(tools, ["remember"]);
}

#[tokio::test]
async fn should_refuse_search_when_web_is_not_allowed() {
    // Arrange
    let mock = MockHttpClient::new();
    push_call(&mock, search_call());
    push_end(&mock);
    let (mut agent, store) = web_agent(&mock, &approving());
    let without_web = TurnSettings {
        capabilities: CapabilitySet::new_profile_default(),
        ..settings(Autonomy::Free)
    };

    // Act
    send_with(&mut agent, &without_web)
        .await
        .expect("tour terminé");

    // Assert
    assert_eq!(last_outcome(&store), ActionOutcome::NotRun);
}

#[tokio::test]
async fn should_count_failed_searches_when_applying_the_limit() {
    // Arrange : cinq recherches sans résultat lisible, puis une sixième.
    let mock = MockHttpClient::new();
    for _ in 0..5 {
        push_call(&mock, search_call());
        mock.push_message_stream(search_reply(&[], "end_turn"));
    }
    push_call(&mock, search_call());
    push_end(&mock);
    let (mut agent, _store) = web_agent(&mock, &approving());

    // Act
    let sent = send_with(&mut agent, &settings(Autonomy::Free)).await;

    // Assert : la douzième requête porte le refus de la sixième recherche.
    sent.expect("tour terminé");
    let refusal = sent_results(&mock, 11).remove(0).to_string();
    assert!(refusal.contains("Limite atteinte"));
}

#[tokio::test]
async fn should_audit_approved_search_as_failed_when_words_left_without_result() {
    // Arrange
    let mock = MockHttpClient::new();
    push_call(&mock, read_call(1));
    push_call(&mock, search_call());
    mock.push_message_stream(search_reply(&[], "end_turn"));
    push_end(&mock);
    let (mut agent, store) = web_agent(&mock, &approving());

    // Act
    let sent = send_with(&mut agent, &settings(Autonomy::Free)).await;

    // Assert
    sent.expect("tour terminé");
    let records = audit_records(&store);
    let search: Vec<_> = records
        .iter()
        .filter(|record| record.tool == "search_web")
        .map(|record| (record.user_response, record.outcome))
        .collect();
    let approved = Some(UserResponse::Approved);
    assert_eq!(
        search,
        [
            (approved, ActionOutcome::Started),
            (approved, ActionOutcome::Failed)
        ]
    );
}

#[tokio::test]
async fn should_note_web_in_memory_when_remembered_after_search() {
    // Arrange
    let mock = MockHttpClient::new();
    push_search(&mock);
    push_call(
        &mock,
        ("remember", json!({ "content": "Le thé coûte 3 €" })),
    );
    push_end(&mock);
    let (mut agent, store) = web_agent(&mock, &approving());

    // Act
    let sent = send_with(&mut agent, &settings(Autonomy::Cautious)).await;

    // Assert
    sent.expect("tour terminé");
    let memories = store.lock().expect("verrou").memories().expect("lus");
    let source = memories[0].source;
    assert!(source.outside.web && !source.outside.file);
}

#[tokio::test]
async fn should_note_web_in_memory_when_rewritten_after_search() {
    // Arrange
    let mock = MockHttpClient::new();
    push_search(&mock);
    let rewrite = json!({ "id": 1, "content": "Le thé coûte 3 €" });
    push_call(&mock, ("update_memory", rewrite));
    push_end(&mock);
    let (mut agent, store) = web_agent(&mock, &approving());
    let source = nexus_storage::MemorySource::default();
    store
        .lock()
        .expect("verrou")
        .remember("Prix à chercher", source, crate::test_support::now())
        .expect("retenu");

    // Act
    let sent = send_with(&mut agent, &settings(Autonomy::Cautious)).await;

    // Assert
    sent.expect("tour terminé");
    let memories = store.lock().expect("verrou").memories().expect("lus");
    assert!(memories[0].source.outside.web);
}
