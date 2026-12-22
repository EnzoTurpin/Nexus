//! Tests de la prudence gardée après une lecture, jusqu'à une nouvelle conversation (ADR-0018, D6).

use std::sync::{Arc, Mutex};

use anthropic::transport::mock::MockHttpClient;
use anthropic::types::beta::messages::BetaMessage;
use nexus_core::{Decision, FixedClock};
use nexus_storage::{ActionOutcome, ProfileStore};
use serde_json::json;
use tokio::sync::mpsc::unbounded_channel;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use super::Agent;
use super::files_tests::{agent, allow, free, last_outcome, read_call, remember_call, server};
use super::test_helpers::{approving, audit_records, calling, send_with};
use crate::confirmation::{ConfirmFuture, ConfirmationAnswer, ConfirmationRequest, Confirmer};
use crate::events::TurnOutcome;
use crate::files::Computer;
use crate::test_support::{FakeConfirmer, compaction_reply, mock_client, now, reply};
use crate::tools::registry::ToolRegistry;
use crate::tools::test_files::FakeFiles;

/// Réponse qui retient un souvenir, arrêtée pour la raison `stop_reason`.
fn remembering(stop_reason: &str) -> BetaMessage {
    let (name, input) = remember_call();
    calling(&[("toolu_2", name, input)], stop_reason)
}

fn push_remembering(mock: &MockHttpClient) {
    mock.push_message_stream(remembering("tool_use"));
    mock.push_message_stream(reply("Retenu.", "end_turn"));
}

/// Agent en mode Libre qui a lu un fichier au premier message, avec les réponses de `mock`.
async fn agent_after_reading(
    mock: &MockHttpClient,
    confirmer: &Arc<FakeConfirmer>,
) -> (Agent, Arc<Mutex<ProfileStore>>) {
    let (mut agent, store) = agent(mock, FakeFiles::reading("texte"), confirmer);
    allow(&store, r"C:\Users\melvyn\Documents");
    send_with(&mut agent, &free()).await.expect("premier tour");
    (agent, store)
}

/// Nouvel agent sur la même base, comme après un redémarrage de NEXUS.
fn restarted(
    mock: &MockHttpClient,
    store: &Arc<Mutex<ProfileStore>>,
    tools: ToolRegistry,
    confirmer: &Arc<FakeConfirmer>,
) -> Agent {
    Agent::with_client(
        mock_client(mock),
        Arc::clone(store),
        Arc::new(FixedClock::new(now())),
        tools,
        confirmer.clone(),
        watch::channel(free()).1,
    )
}

fn asked(confirmer: &FakeConfirmer) -> Vec<&'static str> {
    confirmer.requests().iter().map(|r| r.tool).collect()
}

#[tokio::test]
async fn should_ask_in_next_message_when_file_was_read_before() {
    // Arrange
    let mock = server(&[read_call(1)]);
    push_remembering(&mock);
    let confirmer = approving();
    let (mut agent, store) = agent_after_reading(&mock, &confirmer).await;

    // Act
    send_with(&mut agent, &free()).await.expect("second tour");

    // Assert
    assert_eq!(asked(&confirmer), ["remember"]);
    assert_eq!(last_outcome(&store), ActionOutcome::Succeeded);
}

#[tokio::test]
async fn should_not_ask_when_conversation_is_new_after_a_reading() {
    // Arrange
    let mock = server(&[read_call(1)]);
    push_remembering(&mock);
    let confirmer = approving();
    let (mut agent, store) = agent_after_reading(&mock, &confirmer).await;
    let fresh = agent.start_new_conversation().await;
    fresh.expect("conversation ouverte");

    // Act
    send_with(&mut agent, &free()).await.expect("second tour");

    // Assert
    assert!(confirmer.requests().is_empty());
    assert_eq!(last_outcome(&store), ActionOutcome::Succeeded);
}

#[tokio::test]
async fn should_ask_when_nexus_restarted_after_a_reading() {
    // Arrange
    let mock = server(&[read_call(1)]);
    push_remembering(&mock);
    let confirmer = approving();
    let (_stopped, store) = agent_after_reading(&mock, &confirmer).await;
    let tools = ToolRegistry::standard(&Computer::none()).expect("registre standard");
    let mut agent = restarted(&mock, &store, tools, &confirmer);

    // Act
    send_with(&mut agent, &free()).await.expect("second tour");

    // Assert
    assert_eq!(asked(&confirmer), ["remember"]);
}

#[tokio::test]
async fn should_ask_when_configuration_changed_after_a_reading() {
    // Arrange : les outils disparaissent, puis reviennent ; la conversation est résumée à chaque
    // changement.
    let mock = server(&[read_call(1)]);
    mock.push_message_stream(compaction_reply("Résumé"));
    mock.push_message_stream(reply("Salut", "end_turn"));
    mock.push_message_stream(compaction_reply("Résumé"));
    push_remembering(&mock);
    let confirmer = approving();
    let (_stopped, store) = agent_after_reading(&mock, &confirmer).await;
    let mut bare = restarted(&mock, &store, ToolRegistry::empty(), &confirmer);
    send_with(&mut bare, &free())
        .await
        .expect("tour sans outil");
    let mut agent = restarted(&mock, &store, ToolRegistry::without_computer(), &confirmer);

    // Act
    send_with(&mut agent, &free()).await.expect("second tour");

    // Assert
    assert_eq!(asked(&confirmer), ["remember"]);
}

#[tokio::test]
async fn should_ask_when_conversation_was_summarized_after_a_reading() {
    // Arrange
    let mock = MockHttpClient::new();
    let (name, input) = read_call(1);
    mock.push_message_stream(calling(&[("toolu_1", name, input)], "tool_use"));
    let long: BetaMessage = serde_json::from_value(json!({
        "id": "msg_long", "type": "message", "role": "assistant", "model": "claude-opus-5-5",
        "content": [{ "type": "text", "text": "Voilà." }],
        "stop_reason": "end_turn", "stop_sequence": null,
        "usage": { "input_tokens": 250_000, "output_tokens": 100 }
    }))
    .expect("message valide");
    mock.push_message_stream(long);
    mock.push_message_stream(compaction_reply("Résumé"));
    push_remembering(&mock);
    let confirmer = approving();
    let (mut agent, _store) = agent_after_reading(&mock, &confirmer).await;

    // Act
    send_with(&mut agent, &free()).await.expect("second tour");

    // Assert
    assert_eq!(mock.requests()[2].json()["compaction"]["type"], "summarize");
    assert_eq!(asked(&confirmer), ["remember"]);
}

/// Confirmateur qui déclenche l'arrêt d'urgence au lieu de répondre.
struct Stopping(CancellationToken);

impl Confirmer for Stopping {
    fn confirm<'a>(&'a self, _request: &'a ConfirmationRequest) -> ConfirmFuture<'a> {
        Box::pin(async move {
            self.0.cancel();
            ConfirmationAnswer::Rejected
        })
    }
}

#[tokio::test]
async fn should_mark_conversation_when_stopped_after_reading_in_same_reply() {
    // Arrange
    let mock = MockHttpClient::new();
    let ((read, path), (remember, content)) = (read_call(1), remember_call());
    let calls = [("toolu_1", read, path), ("toolu_2", remember, content)];
    mock.push_message_stream(calling(&calls, "tool_use"));
    let (_unused, store) = agent(&mock, FakeFiles::reading("texte"), &approving());
    allow(&store, r"C:\Users\melvyn\Documents");
    let computer = Computer {
        files: Arc::new(FakeFiles::reading("texte")),
        ..Computer::none()
    };
    let cancel = CancellationToken::new();
    let (settings, receiver) = watch::channel(free());
    let mut agent = Agent::with_client(
        mock_client(&mock),
        Arc::clone(&store),
        Arc::new(FixedClock::new(now())),
        ToolRegistry::standard(&computer).expect("registre standard"),
        Arc::new(Stopping(cancel.clone())),
        receiver,
    );
    let (sender, _receiver) = unbounded_channel();

    // Act
    let outcome = agent.send("Lis la lettre", &sender, &cancel).await;

    // Assert
    drop(settings);
    assert!(matches!(outcome, Ok(TurnOutcome::Cancelled)));
    let store = store.lock().expect("verrou libre");
    let open = store.current_conversation().expect("conversation lue");
    let is_marked = store.has_outside_content(open.expect("conversation ouverte"));
    assert!(is_marked.expect("marque lue"));
}

#[tokio::test]
async fn should_audit_confirm_when_reply_truncated_after_a_reading() {
    // Arrange
    let mock = server(&[read_call(1)]);
    mock.push_message_stream(remembering("max_tokens"));
    let (mut agent, store) = agent_after_reading(&mock, &approving()).await;

    // Act
    send_with(&mut agent, &free()).await.expect("second tour");

    // Assert
    let decisions: Vec<_> = audit_records(&store).iter().map(|r| r.decision).collect();
    assert_eq!(decisions, [Decision::Allow, Decision::Confirm]);
}
