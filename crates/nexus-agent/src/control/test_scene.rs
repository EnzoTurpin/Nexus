//! Décor des tests d'une tâche : une fausse fenêtre et de fausses réponses de Claude.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use anthropic::transport::mock::MockHttpClient;
use anthropic::types::beta::messages::BetaMessage;
use nexus_core::Capability;
use nexus_storage::{ActionOutcome, AppList, ProfileStore};
use serde_json::{Value, json};

use super::TargetKind;
use super::task::{Report, Task, TaskApp};
use super::test_window::{FakePilot, FakeWindow};
use crate::confirmation::ConfirmationAnswer;
use crate::settings::TurnSettings;
use crate::test_support::{FakeConfirmer, reply, settings, tool_context_with};
use crate::tools::ToolContext;

pub(super) const PAGE: TargetKind = TargetKind::Text { multiline: true };

pub(super) struct Scene {
    pub(super) mock: MockHttpClient,
    pub(super) context: ToolContext,
    pub(super) store: Arc<Mutex<ProfileStore>>,
    pub(super) confirmer: Arc<FakeConfirmer>,
    pub(super) pilot: Arc<FakePilot>,
    pub(super) window: Arc<FakeWindow>,
    /// Sites acceptés au départ, dans un navigateur.
    pub(super) sites: Option<BTreeSet<String>>,
}

impl Scene {
    /// Bloc-notes coché par le profil, avec « Clavier et souris » ; Claude donnera `replies`.
    pub(super) fn new(
        window: FakeWindow,
        answer: ConfirmationAnswer,
        replies: Vec<BetaMessage>,
    ) -> Self {
        let mock = MockHttpClient::new();
        for reply in replies {
            mock.push_message_stream(reply);
        }
        let store = Arc::new(Mutex::new(
            ProfileStore::open_in_memory().expect("base ouverte"),
        ));
        choose(&store, AppList::Controlled);
        let mut context = tool_context_with(&store, &mock);
        let confirmer = Arc::new(FakeConfirmer::answering(answer));
        context.confirmer = Arc::<FakeConfirmer>::clone(&confirmer);
        use_settings(&mut context, with_input());
        let window = Arc::new(window);
        Self {
            mock,
            context,
            store,
            confirmer,
            pilot: FakePilot::with(Ok(Arc::clone(&window))),
            window,
            sites: None,
        }
    }

    pub(super) async fn run(&self) -> Option<Report> {
        let app = TaskApp {
            id: "notes".to_owned(),
            name: "Bloc-notes".to_owned(),
            sites: self.sites.clone(),
        };
        let pilot = Arc::<FakePilot>::clone(&self.pilot);
        let window = Arc::<FakeWindow>::clone(&self.window);
        Task::new(
            &self.context,
            pilot,
            window,
            app,
            "Écris bonjour".to_owned(),
        )
        .run()
        .await
    }

    /// Outil et issue de chaque entrée du journal, dans l'ordre.
    pub(super) fn audited(&self) -> Vec<(String, ActionOutcome)> {
        let store = self.store.lock().expect("verrou libre");
        let records = store.audit_log(100).expect("journal relu");
        records
            .into_iter()
            .rev()
            .map(|record| (record.tool, record.outcome))
            .collect()
    }

    pub(super) fn results(&self, request: usize) -> Vec<Value> {
        let sent = self.mock.requests()[request].json();
        let messages = sent["messages"].as_array().expect("messages");
        messages.last().expect("un message")["content"]
            .as_array()
            .expect("résultats")
            .clone()
    }
}

pub(super) fn choose(store: &Mutex<ProfileStore>, list: AppList) {
    let mut store = store.lock().expect("verrou libre");
    store.choose_app_for_tests(list, "notes", "Bloc-notes");
}

pub(super) fn with_input() -> TurnSettings {
    let capabilities = settings()
        .capabilities
        .with(Capability::Screen)
        .with(Capability::Input);
    TurnSettings {
        capabilities,
        ..settings()
    }
}

pub(super) fn use_settings(context: &mut ToolContext, settings: TurnSettings) {
    let (sender, receiver) = tokio::sync::watch::channel(settings);
    std::mem::forget(sender);
    context.settings = receiver;
}

/// Réponse de Claude qui demande `gestures`, dans l'ordre, pour `input_tokens` jetons lus.
pub(super) fn asking_for(gestures: &[(&str, Value)], input_tokens: u64) -> BetaMessage {
    let calls: Vec<Value> = gestures
        .iter()
        .enumerate()
        .map(|(index, (name, input))| {
            json!({ "type": "tool_use", "id": format!("toolu_{index}"), "name": name,
                    "toolset_name": "computer", "input": input })
        })
        .collect();
    serde_json::from_value(json!({
        "id": "msg_test", "type": "message", "role": "assistant", "model": "claude-opus-5-5",
        "content": calls, "stop_reason": "tool_use", "stop_sequence": null,
        "usage": { "input_tokens": input_tokens, "output_tokens": 100 }
    }))
    .expect("message valide")
}

pub(super) fn asking(gestures: &[(&str, Value)]) -> BetaMessage {
    asking_for(gestures, 1_000)
}

pub(super) fn done() -> BetaMessage {
    reply("C'est écrit.", "end_turn")
}

pub(super) fn typing(text: &str) -> (&'static str, Value) {
    ("type", json!({ "text": text }))
}

pub(super) fn looking() -> (&'static str, Value) {
    ("screenshot", json!({}))
}

pub(super) fn editor() -> FakeWindow {
    FakeWindow::showing(PAGE, "Éditeur")
}

pub(super) fn send_button() -> FakeWindow {
    FakeWindow::showing(TargetKind::Control, "Envoyer")
}

pub(super) fn click() -> (&'static str, Value) {
    ("left_click", json!({ "coordinate": [0, 0] }))
}
