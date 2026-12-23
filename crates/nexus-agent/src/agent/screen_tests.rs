//! Tests de l'écran dans la boucle d'outils : quand NEXUS demande, et ce qu'il retient (ADR-0022).

use std::sync::{Arc, Mutex};

use anthropic::transport::mock::MockHttpClient;
use nexus_core::{Autonomy, Capability, CapabilitySet};
use nexus_storage::{ActionOutcome, OutsideContent, ProfileStore};
use serde_json::{Value, json};

use super::Agent;
use super::files_tests::{allow, free, last_outcome, read_call, remember_call};
use super::test_helpers::{approving, calling, send_with, sent_results};
use crate::files::Computer;
use crate::screen::CaptureError;
use crate::settings::TurnSettings;
use crate::test_support::{FakeConfirmer, agent_with_tools, mock_client, reply, search_reply};
use crate::tools::registry::ToolRegistry;
use crate::tools::test_files::FakeFiles;
use crate::tools::test_screen::FakeScreen;

struct Bench {
    mock: MockHttpClient,
    screen: Arc<FakeScreen>,
    confirmer: Arc<FakeConfirmer>,
    agent: Agent,
    store: Arc<Mutex<ProfileStore>>,
}

/// Agent dont le faux serveur répond `calls`, dans l'ordre, puis termine.
fn bench(calls: &[(&'static str, Value)]) -> Bench {
    bench_on(FakeScreen::showing(), calls)
}

/// Comme [`bench`], devant `screen`.
fn bench_on(screen: Arc<FakeScreen>, calls: &[(&'static str, Value)]) -> Bench {
    let mock = MockHttpClient::new();
    for (name, input) in calls {
        mock.push_message_stream(calling(&[("toolu_1", name, input.clone())], "tool_use"));
        push_side_answer(&mock, name);
    }
    mock.push_message_stream(reply("Voilà.", "end_turn"));
    let computer = Computer {
        files: Arc::new(FakeFiles::reading("texte")),
        screen: Arc::<FakeScreen>::clone(&screen),
        ..Computer::none()
    };
    let tools = ToolRegistry::standard(&computer).expect("registre standard");
    let confirmer = approving();
    let (agent, store) = agent_with_tools(
        mock_client(&mock),
        tools,
        Arc::<FakeConfirmer>::clone(&confirmer),
    );
    allow(&store, r"C:\Users\melvyn\Documents");
    Bench {
        mock,
        screen,
        confirmer,
        agent,
        store,
    }
}

/// Réponse de la requête à part que l'outil `name` envoie, s'il en envoie une.
fn push_side_answer(mock: &MockHttpClient, name: &str) {
    if name == "look_at_screen" {
        mock.push_message_stream(reply("Une erreur.", "end_turn"));
    } else if name == "search_web" {
        let content = [
            json!({ "type": "web_search_tool_result", "tool_use_id": "srvtoolu_1", "content": [] }),
            json!({ "type": "text", "text": "Trois euros.", "citations": [
                { "type": "web_search_result_location", "url": "https://example.com/a",
                  "title": "Thé", "cited_text": "3 €", "encrypted_index": "x" }] }),
        ];
        mock.push_message_stream(search_reply(&content, "end_turn"));
    } else if name == "read_web_page" {
        // Page que l'API n'a pas ouverte : seule la demande d'accord compte ici.
        mock.push_message_stream(reply("Illisible.", "end_turn"));
    }
}

fn settings() -> TurnSettings {
    let capabilities = free().capabilities;
    TurnSettings {
        autonomy: Autonomy::Free,
        capabilities: capabilities.with(Capability::Web).with(Capability::Screen),
        ..free()
    }
}

fn look_call() -> (&'static str, Value) {
    ("look_at_screen", json!({ "question": "Quelle erreur ?" }))
}

fn search_call() -> (&'static str, Value) {
    ("search_web", json!({ "query": "erreur 0x80070005" }))
}

impl Bench {
    async fn run(&mut self, settings: &TurnSettings) {
        send_with(&mut self.agent, settings)
            .await
            .expect("tour terminé");
    }

    fn asked(&self) -> Vec<&'static str> {
        let requests = self.confirmer.requests();
        requests.iter().map(|request| request.tool).collect()
    }
}

#[tokio::test]
async fn should_look_without_asking_when_nothing_was_read() {
    // Arrange
    let mut bench = bench(&[look_call()]);

    // Act
    bench.run(&settings()).await;

    // Assert
    assert!(bench.asked().is_empty());
    assert_eq!(last_outcome(&bench.store), ActionOutcome::Succeeded);
}

#[tokio::test]
async fn should_ask_before_looking_when_web_was_read() {
    // Arrange
    let mut bench = bench(&[search_call(), look_call()]);

    // Act
    bench.run(&settings()).await;

    // Assert
    assert_eq!(bench.asked(), ["look_at_screen"]);
}

#[tokio::test]
async fn should_ask_before_looking_when_file_was_read() {
    // Arrange
    let mut bench = bench(&[read_call(1), look_call()]);

    // Act
    bench.run(&settings()).await;

    // Assert
    assert_eq!(bench.asked(), ["look_at_screen"]);
}

#[tokio::test]
async fn should_ask_before_searching_and_acting_when_screen_was_seen() {
    // Arrange
    let mut bench = bench(&[look_call(), search_call(), remember_call()]);

    // Act
    bench.run(&settings()).await;

    // Assert
    assert_eq!(bench.asked(), ["search_web", "remember"]);
}

#[tokio::test]
async fn should_look_once_when_asked_twice_in_a_message() {
    // Arrange
    let mut bench = bench(&[look_call()]);
    let mock = MockHttpClient::new();
    for answer in [
        calling(&[("toolu_1", "look_at_screen", look_call().1)], "tool_use"),
        reply("Une erreur.", "end_turn"),
        calling(&[("toolu_2", "look_at_screen", look_call().1)], "tool_use"),
        reply("Voilà.", "end_turn"),
    ] {
        mock.push_message_stream(answer);
    }
    bench.agent.client = mock_client(&mock);

    // Act
    bench.run(&settings()).await;

    // Assert
    assert_eq!(bench.screen.captures(), 1);
}

#[tokio::test]
async fn should_not_look_again_when_first_capture_failed() {
    // Arrange : la seconde demande arrive avant toute réponse sur l'image, qui n'est jamais partie.
    let mut bench = bench_on(FakeScreen::failing(CaptureError::Away), &[]);
    let mock = MockHttpClient::new();
    for id in ["toolu_1", "toolu_2"] {
        mock.push_message_stream(calling(
            &[(id, "look_at_screen", look_call().1)],
            "tool_use",
        ));
    }
    mock.push_message_stream(reply("Voilà.", "end_turn"));
    bench.agent.client = mock_client(&mock);

    // Act
    bench.run(&settings()).await;

    // Assert
    assert_eq!(bench.screen.captures(), 1);
}

#[tokio::test]
async fn should_ask_before_reading_page_when_screen_was_seen() {
    // Arrange
    let page = json!({ "url": "https://example.com/a", "question": "Quel prix ?" });
    let mut bench = bench(&[search_call(), look_call(), ("read_web_page", page)]);

    // Act
    bench.run(&settings()).await;

    // Assert
    assert_eq!(bench.asked(), ["look_at_screen", "read_web_page"]);
}

#[tokio::test]
async fn should_not_capture_when_screen_is_not_allowed() {
    // Arrange
    let mut bench = bench(&[]);
    let mock = MockHttpClient::new();
    mock.push_message_stream(calling(
        &[("toolu_1", "look_at_screen", look_call().1)],
        "tool_use",
    ));
    mock.push_message_stream(reply("Voilà.", "end_turn"));
    bench.agent.client = mock_client(&mock);
    let without_screen = TurnSettings {
        capabilities: CapabilitySet::new_profile_default(),
        ..settings()
    };

    // Act
    bench.run(&without_screen).await;

    // Assert
    assert_eq!(bench.screen.captures(), 0);
    assert_eq!(last_outcome(&bench.store), ActionOutcome::NotRun);
}

#[tokio::test]
async fn should_keep_image_out_of_conversation_when_screen_was_seen() {
    // Arrange
    let mut bench = bench(&[look_call()]);

    // Act
    bench.run(&settings()).await;

    // Assert : la suite de la conversation reçoit la description, jamais l'image.
    let requests = bench.mock.requests();
    let last = requests.last().expect("requête").json().to_string();
    assert!(!last.contains("base64"));
    let result = sent_results(&bench.mock, 2).remove(0).to_string();
    assert!(result.contains("Une erreur."));
}

#[tokio::test]
async fn should_mark_conversation_with_screen_when_it_was_seen() {
    // Arrange
    let mut bench = bench(&[look_call()]);

    // Act
    bench.run(&settings()).await;

    // Assert
    let store = bench.store.lock().expect("verrou libre");
    let open = store.current_conversation().expect("conversation lue");
    let content = store.outside_content(open.expect("conversation ouverte"));
    let expected = OutsideContent {
        screen: true,
        ..OutsideContent::default()
    };
    assert_eq!(content.expect("marque lue"), expected);
}
