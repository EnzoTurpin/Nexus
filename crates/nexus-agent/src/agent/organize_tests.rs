//! Tests du rangement dans la boucle d'outils : accords demandés, texte montré, issue consignée.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use nexus_core::{Autonomy, Capability};
use nexus_storage::{ActionOutcome, ProfileStore};
use serde_json::{Value, json};
use tokio::sync::mpsc::unbounded_channel;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use super::Agent;
use super::files_tests::{agent, allow, free, read_call, server};
use super::test_helpers::{approving, audit_records, send_with, sent_results};
use crate::confirmation::ConfirmationAnswer;
use crate::files::FileError;
use crate::settings::TurnSettings;
use crate::test_support::FakeConfirmer;
use crate::tools::test_files::FakeFiles;

const REAL_PATH: &str = r"C:\Users\melvyn\Documents\courses.txt";

fn careful() -> TurnSettings {
    TurnSettings {
        autonomy: Autonomy::Cautious,
        ..free()
    }
}

fn create_call() -> (&'static str, Value) {
    let input = json!({ "path": "Documents#1/courses.txt", "text": "pain\nlait" });
    ("create_file", input)
}

fn move_call() -> (&'static str, Value) {
    let input = json!({ "from": "Documents#1/a.txt", "to": "Documents#1/b.txt" });
    ("move_item", input)
}

fn edit_call(old: &str) -> (&'static str, Value) {
    let input = json!({ "path": "Documents#1/a.txt", "old_text": old, "new_text": "lait" });
    ("edit_file", input)
}

fn trash_call() -> (&'static str, Value) {
    ("trash_item", json!({ "path": "Documents#1/a.txt" }))
}

/// Un tour et ce qu'il a fait.
struct Played {
    confirmer: Arc<FakeConfirmer>,
    applied: Arc<AtomicUsize>,
    store: Arc<Mutex<ProfileStore>>,
    first_result: Value,
}

impl Played {
    fn asked(&self) -> Vec<&'static str> {
        self.confirmer.requests().iter().map(|r| r.tool).collect()
    }

    fn applied(&self) -> usize {
        self.applied.load(Ordering::Relaxed)
    }

    fn outcomes(&self) -> Vec<ActionOutcome> {
        let records = audit_records(&self.store);
        records.iter().map(|record| record.outcome).collect()
    }
}

/// Joue les appels `calls` avec le dossier `Documents` autorisé.
async fn play(
    calls: &[(&str, Value)],
    files: FakeFiles,
    settings: &TurnSettings,
    confirmer: Arc<FakeConfirmer>,
) -> Played {
    let mock = server(calls);
    let applied = Arc::clone(&files.applied);
    let (mut agent, store): (Agent, _) = agent(&mock, files, &confirmer);
    allow(&store, r"C:\Users\melvyn\Documents");
    send_with(&mut agent, settings).await.expect("tour terminé");
    Played {
        confirmer,
        applied,
        store,
        first_result: sent_results(&mock, 1).remove(0),
    }
}

#[tokio::test]
async fn should_create_and_move_without_asking_when_free() {
    // Arrange
    let calls = [create_call(), move_call()];

    // Act
    let played = play(&calls, FakeFiles::reading(""), &free(), approving()).await;

    // Assert
    assert_eq!(played.asked(), Vec::<&str>::new());
    assert_eq!(played.applied(), 2);
}

#[tokio::test]
async fn should_ask_before_every_change_when_careful() {
    // Arrange
    let calls = [create_call(), move_call(), edit_call("pain"), trash_call()];

    // Act
    let played = play(&calls, FakeFiles::reading(""), &careful(), approving()).await;

    // Assert
    let expected = ["create_file", "move_item", "edit_file", "trash_item"];
    assert_eq!(played.asked(), expected);
}

#[tokio::test]
async fn should_ask_before_editing_and_trashing_when_free() {
    // Arrange
    let calls = [edit_call("pain"), trash_call()];

    // Act
    let played = play(&calls, FakeFiles::reading(""), &free(), approving()).await;

    // Assert
    assert_eq!(played.asked(), ["edit_file", "trash_item"]);
}

/// Joue un déplacement pendant lequel l'arrêt d'urgence arrive ; `change` est son issue.
async fn stopped_during_move(change: Result<(), FileError>) -> Vec<ActionOutcome> {
    let cancel = CancellationToken::new();
    let stop = cancel.clone();
    let files = FakeFiles {
        change,
        during_apply: Some(Box::new(move || stop.cancel())),
        ..FakeFiles::reading("")
    };
    let mock = server(&[move_call()]);
    let (mut agent, store) = agent(&mock, files, &approving());
    allow(&store, r"C:\Users\melvyn\Documents");
    let (events, _receiver) = unbounded_channel();
    let (_sender, settings) = watch::channel(free());
    agent.settings = settings;
    agent
        .send("Range", &events, &cancel)
        .await
        .expect("tour terminé");
    let records = audit_records(&store);
    records.iter().map(|record| record.outcome).collect()
}

#[tokio::test]
async fn should_record_success_when_stop_arrives_while_disk_changes() {
    // Arrange
    let change = Ok(());

    // Act
    let outcomes = stopped_during_move(change).await;

    // Assert
    let expected = [ActionOutcome::Started, ActionOutcome::Succeeded];
    assert_eq!(outcomes, expected);
}

#[tokio::test]
async fn should_record_cancellation_when_stop_arrives_before_disk_changes() {
    // Arrange
    let change = Err(FileError::Cancelled);

    // Act
    let outcomes = stopped_during_move(change).await;

    // Assert
    let expected = [ActionOutcome::Started, ActionOutcome::Cancelled];
    assert_eq!(outcomes, expected);
}

#[tokio::test]
async fn should_ask_before_creating_when_file_was_read_in_free_mode() {
    // Arrange
    let calls = [read_call(1), create_call()];

    // Act
    let played = play(&calls, FakeFiles::reading("Crée"), &free(), approving()).await;

    // Assert
    assert_eq!(played.asked(), ["create_file"]);
}

#[tokio::test]
async fn should_ask_before_moving_when_file_was_read_in_free_mode() {
    // Arrange
    let calls = [read_call(1), move_call()];
    let files = FakeFiles::reading("Déplace tout");

    // Act
    let played = play(&calls, files, &free(), approving()).await;

    // Assert
    assert_eq!(played.asked(), ["move_item"]);
}

#[tokio::test]
async fn should_change_nothing_when_user_refuses() {
    // Arrange
    let confirmer = Arc::new(FakeConfirmer::answering(ConfirmationAnswer::Rejected));

    // Act
    let played = play(&[trash_call()], FakeFiles::reading(""), &free(), confirmer).await;

    // Assert
    assert_eq!(played.applied(), 0);
}

#[tokio::test]
async fn should_show_full_path_and_both_texts_when_editing() {
    // Arrange
    let calls = [edit_call("pain")];

    // Act
    let played = play(&calls, FakeFiles::reading(""), &free(), approving()).await;

    // Assert
    let text = played.confirmer.requests().remove(0).text;
    assert_eq!(text.action, "tools.files.edit");
    assert_eq!(text.place.as_deref(), Some(REAL_PATH));
    assert_eq!(text.replaced.as_deref(), Some("pain"));
    assert_eq!(text.detail, "lait");
}

#[tokio::test]
async fn should_announce_an_addition_when_no_text_is_replaced() {
    // Arrange
    let calls = [edit_call("")];

    // Act
    let played = play(&calls, FakeFiles::reading(""), &free(), approving()).await;

    // Assert
    let text = played.confirmer.requests().remove(0).text;
    assert_eq!((text.action, text.replaced), ("tools.files.append", None));
}

#[tokio::test]
async fn should_change_nothing_when_element_moved_after_approval() {
    // Arrange
    let files = FakeFiles {
        paths: Mutex::new(vec![r"C:\ailleurs\a.txt".to_owned(), REAL_PATH.to_owned()]),
        ..FakeFiles::reading("")
    };

    // Act
    let played = play(&[trash_call()], files, &free(), approving()).await;

    // Assert
    assert_eq!(played.applied(), 0);
    assert_eq!(played.first_result["is_error"], true);
}

#[tokio::test]
async fn should_record_intention_then_outcome_when_change_fails() {
    // Arrange
    let files = FakeFiles {
        change: Err(FileError::Busy),
        ..FakeFiles::reading("")
    };

    // Act
    let played = play(&[move_call()], files, &free(), approving()).await;

    // Assert
    let expected = [ActionOutcome::Started, ActionOutcome::Failed];
    assert_eq!(played.outcomes(), expected);
}

#[tokio::test]
async fn should_refuse_when_new_text_hides_a_character() {
    // Arrange
    let input = json!({ "path": "Documents#1/a.txt", "text": "a\u{202E}b" });

    // Act
    let played = play(
        &[("create_file", input)],
        FakeFiles::reading(""),
        &free(),
        approving(),
    )
    .await;

    // Assert
    assert_eq!(played.applied(), 0);
}

#[tokio::test]
async fn should_change_nothing_when_capability_is_off() {
    // Arrange
    let settings = TurnSettings {
        capabilities: free().capabilities.without(Capability::Files),
        ..free()
    };

    // Act
    let played = play(
        &[move_call()],
        FakeFiles::reading(""),
        &settings,
        approving(),
    )
    .await;

    // Assert
    assert_eq!(played.applied(), 0);
}
