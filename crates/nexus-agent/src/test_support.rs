//! Outils partagés par les tests de l'agent : faux serveur de l'API et réponses types.

use std::sync::{Arc, Mutex};

use anthropic::Client;
use anthropic::transport::Body;
use anthropic::transport::mock::{InstantSleep, MockHttpClient};
use anthropic::types::beta::messages::BetaMessage;
use futures_util::StreamExt;
use futures_util::stream;
use jiff::Timestamp;
use nexus_core::{Autonomy, Capability, CapabilitySet, FixedClock, MicroUsd};
use nexus_storage::{Configuration, ConversationId, ProfileStore};
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use crate::agent::Agent;
use crate::client::ModelClient;
use crate::confirmation::{ConfirmFuture, ConfirmationAnswer, ConfirmationRequest, Confirmer};
use crate::settings::TurnSettings;
use crate::side::SideRequests;
use crate::store::SharedStore;
use crate::tools::ToolContext;
use crate::tools::registry::ToolRegistry;

pub(crate) fn now() -> Timestamp {
    "2026-12-17T13:05:00Z".parse().expect("instant valide")
}

/// Client branché sur `mock`, sans nouvelle tentative ni attente entre deux essais.
pub(crate) fn mock_client(mock: &MockHttpClient) -> ModelClient {
    let client = Client::builder()
        .api_key("test-key")
        .http_client(mock.clone())
        .async_sleep(InstantSleep::new())
        .max_retries(0)
        .build()
        .expect("client de test valide");
    ModelClient::from_client(client)
}

/// Client branché sur `mock` avec la vraie minuterie : une réponse qui reste ouverte n'expire
/// pas aussitôt, ce qui laisse le temps d'annuler.
pub(crate) fn mock_client_with_timer(mock: &MockHttpClient) -> ModelClient {
    let client = Client::builder()
        .api_key("test-key")
        .http_client(mock.clone())
        .max_retries(0)
        .build()
        .expect("client de test valide");
    ModelClient::from_client(client)
}

/// Agent branché sur `mock` et sur un stockage en mémoire, qu'il renvoie aussi.
pub(crate) fn mock_agent(mock: &MockHttpClient) -> (Agent, Arc<Mutex<ProfileStore>>) {
    agent_with(mock_client(mock))
}

/// Agent qui utilise `client` et un stockage en mémoire, qu'il renvoie aussi. Il n'a aucun outil.
pub(crate) fn agent_with(client: ModelClient) -> (Agent, Arc<Mutex<ProfileStore>>) {
    let confirmer = Arc::new(FakeConfirmer::answering(ConfirmationAnswer::Approved));
    agent_with_tools(client, ToolRegistry::empty(), confirmer)
}

/// Agent qui utilise `client`, `tools`, `confirmer` et un stockage en mémoire, qu'il renvoie
/// aussi.
pub(crate) fn agent_with_tools(
    client: ModelClient,
    tools: ToolRegistry,
    confirmer: Arc<dyn Confirmer>,
) -> (Agent, Arc<Mutex<ProfileStore>>) {
    agent_with_clock(client, tools, confirmer, Arc::new(FixedClock::new(now())))
}

/// Comme [`agent_with_tools`], avec l'horloge donnée.
pub(crate) fn agent_with_clock(
    client: ModelClient,
    tools: ToolRegistry,
    confirmer: Arc<dyn Confirmer>,
    clock: Arc<dyn nexus_core::Clock>,
) -> (Agent, Arc<Mutex<ProfileStore>>) {
    let store = Arc::new(Mutex::new(
        ProfileStore::open_in_memory().expect("stockage en mémoire"),
    ));
    let (_closed, receiver) = tokio::sync::watch::channel(TurnSettings::closed());
    let mut agent = Agent::with_client(
        client,
        Arc::clone(&store),
        clock,
        tools,
        confirmer,
        receiver,
    );
    agent.use_settings(settings());
    (agent, store)
}

/// Contexte d'outil sur `store`, sans réponse prévue pour le web.
pub(crate) fn tool_context(store: &Arc<Mutex<ProfileStore>>) -> ToolContext {
    tool_context_with(store, &MockHttpClient::new())
}

/// Comme [`tool_context`], avec les réponses de `mock` pour le web.
pub(crate) fn tool_context_with(
    store: &Arc<Mutex<ProfileStore>>,
    mock: &MockHttpClient,
) -> ToolContext {
    let store = SharedStore::new(Arc::clone(store));
    let (sender, receiver) = tokio::sync::watch::channel(settings_with_screen());
    // Sans émetteur, les réglages passeraient pour retirés : il vit aussi longtemps que les tests.
    std::mem::forget(sender);
    ToolContext {
        settings: receiver,
        store: store.clone(),
        now: now(),
        side: SideRequests {
            client: mock_client(mock),
            store,
            clock: Arc::new(FixedClock::new(now())),
            monthly_budget: None,
            cap: None,
            task_cap: None,
            cancel: CancellationToken::new(),
        },
        confirmer: Arc::new(FakeConfirmer::answering(ConfirmationAnswer::Approved)),
        events: tokio::sync::mpsc::unbounded_channel().0,
        memory_source: nexus_storage::MemorySource::default(),
    }
}

/// Réglages d'un profil prudent, avec les capacités par défaut et sans budget.
pub(crate) fn settings() -> TurnSettings {
    TurnSettings {
        monthly_budget: None,
        autonomy: Autonomy::Cautious,
        capabilities: CapabilitySet::new_profile_default(),
    }
}

/// Réglages par défaut avec la capacité de regarder l'écran.
fn settings_with_screen() -> TurnSettings {
    let capabilities = settings().capabilities.with(Capability::Screen);
    TurnSettings {
        capabilities,
        ..settings()
    }
}

/// Réglages par défaut avec le budget mensuel `budget`.
pub(crate) fn settings_with_budget(budget: MicroUsd) -> TurnSettings {
    TurnSettings {
        monthly_budget: Some(budget),
        ..settings()
    }
}

/// Confirmateur qui donne toujours la même réponse et garde les demandes reçues.
pub(crate) struct FakeConfirmer {
    answer: ConfirmationAnswer,
    requests: Mutex<Vec<ConfirmationRequest>>,
}

impl FakeConfirmer {
    pub(crate) const fn answering(answer: ConfirmationAnswer) -> Self {
        Self {
            answer,
            requests: Mutex::new(Vec::new()),
        }
    }

    pub(crate) fn requests(&self) -> Vec<ConfirmationRequest> {
        self.requests.lock().expect("verrou libre").clone()
    }
}

impl Confirmer for FakeConfirmer {
    fn confirm<'a>(&'a self, request: &'a ConfirmationRequest) -> ConfirmFuture<'a> {
        self.requests
            .lock()
            .expect("verrou libre")
            .push(request.clone());
        let answer = self.answer;
        Box::pin(async move { answer })
    }
}

/// Réponse de Claude avec `text`, arrêtée pour `stop_reason`.
pub(crate) fn reply(text: &str, stop_reason: &str) -> BetaMessage {
    serde_json::from_value(json!({
        "id": "msg_test", "type": "message", "role": "assistant",
        "model": "claude-opus-5-5",
        "content": [{ "type": "text", "text": text }],
        "stop_reason": stop_reason, "stop_sequence": null,
        "usage": { "input_tokens": 1_000, "output_tokens": 100 }
    }))
    .expect("message valide")
}

/// Événements d'une réponse en continu avec `text`, dont l'événement final porte `usage`.
pub(crate) fn reply_events_with_usage(text: &str, usage: Value) -> Vec<(String, Value)> {
    let events = [
        json!({ "type": "message_start", "message": {
            "id": "msg_test", "type": "message", "role": "assistant",
            "model": "claude-opus-5-5", "content": [], "stop_reason": null,
            "stop_sequence": null, "usage": { "input_tokens": 1_000, "output_tokens": 1 } } }),
        json!({ "type": "content_block_start", "index": 0,
                "content_block": { "type": "text", "text": "" } }),
        json!({ "type": "content_block_delta", "index": 0,
                "delta": { "type": "text_delta", "text": text } }),
        json!({ "type": "content_block_stop", "index": 0 }),
        json!({ "type": "message_delta",
                "delta": { "stop_reason": "end_turn", "stop_sequence": null },
                "usage": usage }),
        json!({ "type": "message_stop" }),
    ];
    events
        .into_iter()
        .map(|event| (event["type"].as_str().unwrap_or("").to_owned(), event))
        .collect()
}

/// Événements d'une réponse en continu avec `text`.
pub(crate) fn reply_events(text: &str) -> Vec<(String, Value)> {
    reply_events_with_usage(text, json!({ "output_tokens": 100 }))
}

/// Réponse en continu qui envoie le début d'un message puis reste ouverte.
pub(crate) fn push_open_stream(mock: &MockHttpClient, text: &str) {
    let mut events = reply_events(text);
    events.truncate(3);
    let body = events
        .iter()
        .map(|(name, data)| format!("event: {name}\ndata: {data}\n\n"))
        .collect::<String>();
    let chunks = stream::iter([Ok::<_, std::io::Error>(body)]).chain(stream::pending());
    let response = http::Response::builder()
        .header(http::header::CONTENT_TYPE, "text/event-stream")
        .body(Body::from_stream(chunks))
        .expect("réponse valide");
    mock.push_response(response);
}

/// Annule dès que la requête est partie : un délai fixe l'annulerait parfois avant, sans rien coûter.
pub(crate) async fn cancel_once_sent(mock: &MockHttpClient, cancel: &CancellationToken) {
    while mock.requests().is_empty() {
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
    }
    cancel.cancel();
}

/// Réponse du petit modèle à une recherche sur le web, qui en a facturé une.
pub(crate) fn search_reply(content: &[Value], stop_reason: &str) -> BetaMessage {
    serde_json::from_value(json!({
        "id": "msg_search", "type": "message", "role": "assistant",
        "model": "claude-haiku-5-5", "content": content,
        "stop_reason": stop_reason, "stop_sequence": null,
        "usage": { "input_tokens": 2_000, "output_tokens": 200,
                   "server_tool_use": { "web_search_requests": 1, "web_fetch_requests": 0 } }
    }))
    .expect("message valide")
}

/// Ouvre une conversation dans `store`.
pub(crate) fn open_conversation(store: &mut ProfileStore) -> ConversationId {
    let configuration = Configuration {
        system: "\"test\"".to_owned(),
        tools: "[]".to_owned(),
    };
    store
        .open_conversation(&configuration, now())
        .expect("conversation ouverte")
}

/// Réponse à une requête de compaction, avec le résumé `summary`.
pub(crate) fn compaction_reply(summary: &str) -> BetaMessage {
    serde_json::from_value(json!({
        "id": "msg_compaction", "type": "message", "role": "assistant",
        "model": "claude-opus-5-5",
        "content": [{ "type": "compaction", "content": summary,
                      "encrypted_content": null, "signature": "signature" }],
        "stop_reason": "compaction", "stop_sequence": null,
        "usage": { "input_tokens": 0, "output_tokens": 0, "iterations": [
            { "type": "compaction", "input_tokens": 200_000, "output_tokens": 2_000 }
        ] }
    }))
    .expect("message valide")
}
