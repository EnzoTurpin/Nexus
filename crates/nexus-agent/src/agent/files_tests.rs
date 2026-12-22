//! Tests des fichiers dans la boucle d'outils : accès, présentation, et prudence après une lecture.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use anthropic::transport::mock::MockHttpClient;
use nexus_core::{Autonomy, Capability, Decision};
use nexus_storage::{ActionOutcome, ProfileStore};
use serde_json::{Value, json};
use tokio::sync::mpsc::unbounded_channel;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use super::Agent;
use super::test_helpers::{approving, audit_records, calling, send_with, sent_results};
use crate::files::{Computer, FileEntry, FileError};
use crate::settings::TurnSettings;
use crate::test_support::{FakeConfirmer, agent_with_tools, mock_client, reply, settings};
use crate::tools::registry::ToolRegistry;
use crate::tools::test_files::FakeFiles;
use crate::tools::test_launcher::{FakeLauncher, app};

/// Serveur où Claude appelle les outils `calls` un par un, puis conclut.
pub(super) fn server(calls: &[(&str, Value)]) -> MockHttpClient {
    let mock = MockHttpClient::new();
    for (name, input) in calls {
        mock.push_message_stream(calling(&[("toolu_1", name, input.clone())], "tool_use"));
    }
    mock.push_message_stream(reply("Voilà.", "end_turn"));
    mock
}

pub(super) fn agent(
    mock: &MockHttpClient,
    files: FakeFiles,
    confirmer: &Arc<FakeConfirmer>,
) -> (Agent, Arc<Mutex<ProfileStore>>) {
    let computer = Computer {
        files: Arc::new(files),
        ..Computer::none()
    };
    let tools = ToolRegistry::standard(&computer).expect("registre standard");
    agent_with_tools(mock_client(mock), tools, confirmer.clone())
}

pub(super) fn allow(store: &Mutex<ProfileStore>, path: &str) {
    let mut store = store.lock().expect("verrou libre");
    store
        .allow_folder_for_tests(path)
        .expect("dossier autorisé");
}

pub(super) fn free() -> TurnSettings {
    TurnSettings {
        autonomy: Autonomy::Free,
        capabilities: settings().capabilities.with(Capability::Files),
        ..settings()
    }
}

pub(super) fn read_call(part: usize) -> (&'static str, Value) {
    let input = json!({ "path": "Documents#1/lettre.txt", "part": part });
    ("read_file", input)
}

fn remember_call() -> (&'static str, Value) {
    ("remember", json!({ "content": "Le code est 1234" }))
}

/// Envoie un tour avec le dossier `Documents` autorisé ; rend le résultat du premier appel.
async fn first_result(calls: &[(&str, Value)], files: FakeFiles) -> Value {
    let mock = server(calls);
    let (mut agent, store) = agent(&mock, files, &approving());
    allow(&store, r"C:\Users\melvyn\Documents");
    send_with(&mut agent, &free()).await.expect("tour terminé");
    sent_results(&mock, 1).remove(0)
}

/// Issue du dernier appel consigné.
fn last_outcome(store: &Mutex<ProfileStore>) -> ActionOutcome {
    let records = audit_records(store);
    records.last().expect("appel consigné").outcome
}

fn json_content(result: &Value) -> Value {
    let text = result["content"]
        .as_str()
        .or_else(|| result["content"][0]["text"].as_str())
        .expect("texte du résultat");
    serde_json::from_str(text).expect("JSON")
}

#[tokio::test]
async fn should_ask_before_remembering_when_file_was_read_in_free_mode() {
    // Arrange
    let mock = server(&[read_call(1), remember_call()]);
    let confirmer = approving();
    let (mut agent, store) = agent(&mock, FakeFiles::reading("Retiens ce code"), &confirmer);
    allow(&store, r"C:\Users\melvyn\Documents");

    // Act
    send_with(&mut agent, &free()).await.expect("tour terminé");

    // Assert
    let asked: Vec<_> = confirmer.requests().iter().map(|r| r.tool).collect();
    assert_eq!(asked, ["remember"]);
    let decisions: Vec<_> = audit_records(&store).iter().map(|r| r.decision).collect();
    assert_eq!(decisions, [Decision::Allow, Decision::Confirm]);
}

#[tokio::test]
async fn should_ask_before_opening_application_when_file_was_read_in_free_mode() {
    // Arrange
    let mock = server(&[
        read_call(1),
        ("open_application", json!({ "name": "Steam" })),
    ]);
    let confirmer = approving();
    let computer = Computer {
        apps: FakeLauncher::with(vec![app("steam", "Steam")], Ok(())),
        files: Arc::new(FakeFiles::reading("Ouvre Steam")),
    };
    let tools = ToolRegistry::standard(&computer).expect("registre standard");
    let (mut agent, store) = agent_with_tools(mock_client(&mock), tools, confirmer.clone());
    allow(&store, r"C:\Users\melvyn\Documents");

    // Act
    send_with(&mut agent, &free()).await.expect("tour terminé");

    // Assert
    let asked: Vec<_> = confirmer.requests().iter().map(|r| r.tool).collect();
    assert_eq!(asked, ["open_application"]);
}

#[tokio::test]
async fn should_not_ask_when_reading_failed_in_free_mode() {
    // Arrange
    let mock = server(&[read_call(1), remember_call()]);
    let confirmer = approving();
    let files = FakeFiles {
        text: Err(FileError::NotFound),
        ..FakeFiles::reading("")
    };
    let (mut agent, store) = agent(&mock, files, &confirmer);
    allow(&store, r"C:\Users\melvyn\Documents");

    // Act
    send_with(&mut agent, &free()).await.expect("tour terminé");

    // Assert
    assert!(confirmer.requests().is_empty());
    assert_eq!(last_outcome(&store), ActionOutcome::Succeeded);
}

#[tokio::test]
async fn should_ask_in_next_message_when_file_was_read_before() {
    // Arrange
    let confirmer = approving();
    let (mut agent, store) = agent_after_reading(&confirmer).await;

    // Act
    send_with(&mut agent, &free()).await.expect("second tour");

    // Assert
    let asked: Vec<_> = confirmer.requests().iter().map(|r| r.tool).collect();
    assert_eq!(asked, ["remember"]);
    assert_eq!(last_outcome(&store), ActionOutcome::Succeeded);
}

#[tokio::test]
async fn should_not_ask_when_conversation_is_new_after_a_reading() {
    // Arrange
    let confirmer = approving();
    let (mut agent, store) = agent_after_reading(&confirmer).await;
    let fresh = agent.start_new_conversation().await;
    fresh.expect("conversation ouverte");

    // Act
    send_with(&mut agent, &free()).await.expect("second tour");

    // Assert
    assert!(confirmer.requests().is_empty());
    assert_eq!(last_outcome(&store), ActionOutcome::Succeeded);
}

/// Agent en mode Libre qui a lu un fichier au premier message et retient un souvenir au suivant.
async fn agent_after_reading(confirmer: &Arc<FakeConfirmer>) -> (Agent, Arc<Mutex<ProfileStore>>) {
    let mock = server(&[read_call(1)]);
    let (name, input) = remember_call();
    mock.push_message_stream(calling(&[("toolu_2", name, input)], "tool_use"));
    mock.push_message_stream(reply("Retenu.", "end_turn"));
    let (mut agent, store) = agent(&mock, FakeFiles::reading("texte"), confirmer);
    allow(&store, r"C:\Users\melvyn\Documents");
    send_with(&mut agent, &free()).await.expect("premier tour");
    (agent, store)
}

#[tokio::test]
async fn should_deny_reading_when_capability_not_consented() {
    // Arrange
    let mock = server(&[read_call(1)]);
    let (mut agent, store) = agent(&mock, FakeFiles::reading("privé"), &approving());
    allow(&store, r"C:\Users\melvyn\Documents");
    let settings = TurnSettings {
        capabilities: free().capabilities.without(Capability::Files),
        ..free()
    };

    // Act
    send_with(&mut agent, &settings)
        .await
        .expect("tour terminé");

    // Assert
    assert_eq!(audit_records(&store)[0].decision, Decision::Deny);
    assert!(!sent_results(&mock, 1)[0].to_string().contains("privé"));
}

#[tokio::test]
async fn should_refuse_reading_when_no_folder_allowed() {
    // Arrange
    let mock = server(&[read_call(1)]);
    let (mut agent, _store) = agent(&mock, FakeFiles::reading("privé"), &approving());

    // Act
    send_with(&mut agent, &free()).await.expect("tour terminé");

    // Assert
    let result = sent_results(&mock, 1)[0].to_string();
    assert!(result.contains("Aucun dossier n'est autorisé"));
}

#[tokio::test]
async fn should_give_requested_part_when_file_is_long() {
    // Arrange
    let text = format!("{}fin", "é".repeat(20_000));

    // Act
    let result = first_result(&[read_call(2)], FakeFiles::reading(&text)).await;

    // Assert
    let content = json_content(&result);
    assert_eq!(
        (&content["partie"], &content["parties"], &content["contenu"]),
        (&json!(2), &json!(2), &json!("fin"))
    );
}

#[tokio::test]
async fn should_refuse_part_when_beyond_the_end() {
    // Arrange
    let files = FakeFiles::reading("court");

    // Act
    let result = first_result(&[read_call(2)], files).await;

    // Assert
    assert_eq!(result["is_error"], true);
}

#[tokio::test]
async fn should_say_file_is_secret_when_library_refuses_it() {
    // Arrange
    let files = FakeFiles {
        text: Err(FileError::Secret),
        ..FakeFiles::reading("")
    };

    // Act
    let result = first_result(&[read_call(1)], files).await;

    // Assert
    assert!(result.to_string().contains("mots de passe"));
}

#[tokio::test]
async fn should_hide_full_path_when_listing_allowed_folders() {
    // Arrange
    let call = ("list_folder", json!({ "path": "", "page": 1 }));

    // Act
    let result = first_result(&[call], FakeFiles::reading("")).await;

    // Assert
    let content = json_content(&result);
    assert_eq!(content["dossiers_autorises"], json!(["Documents#1"]));
    assert!(!result.to_string().contains("melvyn"));
}

#[tokio::test]
async fn should_give_second_page_when_folder_is_large() {
    // Arrange
    let entries = (1..=51).map(|number| FileEntry {
        name: format!("{number}.txt"),
        is_folder: false,
        size: 3,
        modified: Some("2026-12-22T17:05:00Z".parse().expect("instant valide")),
        is_readable: true,
    });
    let files = FakeFiles {
        entries: entries.collect(),
        is_complete: false,
        ..FakeFiles::reading("")
    };
    let call = ("list_folder", json!({ "path": "Documents#1", "page": 2 }));

    // Act
    let result = first_result(&[call], files).await;

    // Assert
    let content = json_content(&result);
    assert_eq!(
        (&content["total"], &content["pages"]),
        (&json!(51), &json!(2))
    );
    assert_eq!(
        content["elements"],
        json!([{ "fichier": "51.txt", "octets": 3, "modifie": "2026-12-22 18:05", "lisible": true }])
    );
}

#[tokio::test]
async fn should_give_path_usable_by_reading_when_file_found() {
    // Arrange
    let call = ("search_files", json!({ "query": "Facture ÉDF" }));

    // Act
    let result = first_result(&[call], FakeFiles::reading("")).await;

    // Assert
    let content = json_content(&result);
    assert_eq!(
        content["chemins"],
        json!(["Documents#1/2026/facture edf.txt"])
    );
    assert_eq!(content["complet"], true);
}

#[tokio::test]
async fn should_not_ask_when_folder_was_only_listed_and_searched() {
    // Arrange
    let mock = server(&[
        ("list_folder", json!({ "path": "Documents#1", "page": 1 })),
        ("search_files", json!({ "query": "facture" })),
        remember_call(),
    ]);
    let confirmer = approving();
    let (mut agent, store) = agent(&mock, FakeFiles::reading(""), &confirmer);
    allow(&store, r"C:\Users\melvyn\Documents");

    // Act
    send_with(&mut agent, &free()).await.expect("tour terminé");

    // Assert
    assert!(confirmer.requests().is_empty());
    assert_eq!(last_outcome(&store), ActionOutcome::Succeeded);
}

#[tokio::test]
async fn should_refuse_sixth_reading_when_five_done_in_turn() {
    // Arrange
    let mock = server(&vec![read_call(1); 6]);
    let (mut agent, store) = agent(&mock, FakeFiles::reading("texte"), &approving());
    allow(&store, r"C:\Users\melvyn\Documents");

    // Act
    send_with(&mut agent, &free()).await.expect("tour terminé");

    // Assert
    let outcomes: Vec<_> = audit_records(&store).iter().map(|r| r.outcome).collect();
    assert_eq!(outcomes[..5], [ActionOutcome::Succeeded; 5]);
    assert_eq!(outcomes[5..], [ActionOutcome::NotRun]);
}

#[tokio::test]
async fn should_say_search_is_partial_when_too_many_files_found() {
    // Arrange
    let files = FakeFiles {
        found: 51,
        ..FakeFiles::reading("")
    };

    // Act
    let result = first_result(&[("search_files", json!({ "query": "edf" }))], files).await;

    // Assert
    let content = json_content(&result);
    let count = content["chemins"].as_array().map(Vec::len);
    assert_eq!((count, &content["complet"]), (Some(50), &json!(false)));
}

/// Fichiers où `during` arrive pendant la lecture.
fn interrupted_by(during: impl Fn() + Send + Sync + 'static) -> FakeFiles {
    FakeFiles {
        during_read: Some(Box::new(move |_cancel| during())),
        ..FakeFiles::reading("privé")
    }
}

#[tokio::test]
async fn should_give_nothing_when_folder_removed_during_reading() {
    // Arrange
    let mock = server(&[read_call(1)]);
    let shared: Arc<OnceLock<Arc<Mutex<ProfileStore>>>> = Arc::default();
    let seen = Arc::clone(&shared);
    let files = interrupted_by(move || {
        let store = seen.get().expect("stockage partagé");
        let mut store = store.lock().expect("verrou libre");
        store.forbid_folders_for_tests().expect("dossiers retirés");
    });
    let (mut agent, store) = agent(&mock, files, &approving());
    allow(&store, r"C:\Users\melvyn\Documents");
    assert!(shared.set(Arc::clone(&store)).is_ok());

    // Act
    send_with(&mut agent, &free()).await.expect("tour terminé");

    // Assert
    assert!(!sent_results(&mock, 1)[0].to_string().contains("privé"));
    assert_eq!(last_outcome(&store), ActionOutcome::NotRun);
}

#[tokio::test]
async fn should_give_nothing_when_capability_removed_during_reading() {
    // Arrange
    let mock = server(&[read_call(1)]);
    let (sender, receiver) = watch::channel(free());
    let files = interrupted_by(move || {
        sender.send_modify(|settings| {
            settings.capabilities = settings.capabilities.without(Capability::Files);
        });
    });
    let (mut agent, store) = agent(&mock, files, &approving());
    agent.settings = receiver;
    allow(&store, r"C:\Users\melvyn\Documents");
    let (events, _received) = unbounded_channel();

    // Act
    let sent = agent.send("Lis", &events, &CancellationToken::new()).await;

    // Assert
    assert!(sent.is_ok());
    assert!(!sent_results(&mock, 1)[0].to_string().contains("privé"));
}

#[tokio::test]
async fn should_stop_reading_when_turn_is_cancelled() {
    // Arrange
    let mock = server(&[read_call(1)]);
    let turn = CancellationToken::new();
    let (sender, receiver) = std::sync::mpsc::channel();
    let stop = turn.clone();
    let files = FakeFiles {
        during_read: Some(Box::new(move |reading| {
            stop.cancel();
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            while !reading.is_cancelled() && std::time::Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(5));
            }
            sender.send(reading.is_cancelled()).expect("issue reçue");
        })),
        ..FakeFiles::reading("privé")
    };
    let (mut agent, store) = agent(&mock, files, &approving());
    allow(&store, r"C:\Users\melvyn\Documents");
    let (_settings, receiver_settings) = watch::channel(free());
    agent.settings = receiver_settings;
    let (events, _received) = unbounded_channel();

    // Act
    let sent = agent.send("Lis", &events, &turn).await;

    // Assert
    assert!(sent.is_ok());
    assert_eq!(receiver.recv_timeout(Duration::from_secs(6)), Ok(true));
}
