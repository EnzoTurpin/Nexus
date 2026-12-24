//! Décor des tests d'une tâche : une fausse fenêtre et de fausses réponses de Claude.

use std::sync::{Arc, Mutex};

use anthropic::transport::mock::MockHttpClient;
use anthropic::types::beta::messages::BetaMessage;
use nexus_core::Capability;
use nexus_storage::{ActionOutcome, AppList, ProfileStore};
use serde_json::Value;

use super::TargetKind;
use super::task::{Report, Task, TaskApp};
use super::test_window::{FakePilot, FakeWindow};
use crate::confirmation::ConfirmationAnswer;
use crate::settings::TurnSettings;
use crate::test_support::{FakeConfirmer, settings, tool_context_with};
use crate::tools::ToolContext;

pub(super) const PAGE: TargetKind = TargetKind::Text { multiline: true };

pub(super) struct Scene {
    pub(super) mock: MockHttpClient,
    pub(super) context: ToolContext,
    pub(super) store: Arc<Mutex<ProfileStore>>,
    pub(super) confirmer: Arc<FakeConfirmer>,
    pub(super) pilot: Arc<FakePilot>,
    pub(super) window: Arc<FakeWindow>,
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
        }
    }

    pub(super) async fn run(&self) -> Option<Report> {
        let app = TaskApp {
            id: "notes".to_owned(),
            name: "Bloc-notes".to_owned(),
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
