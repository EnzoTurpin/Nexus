//! Outils des tests de l'agent : envoi d'un tour et lecture de ce qui a été enregistré ou envoyé.

use std::sync::{Arc, Mutex};

use anthropic::transport::mock::MockHttpClient;
use anthropic::types::beta::messages::BetaMessage;
use nexus_core::{BillingMonth, MicroUsd};
use nexus_storage::{AuditRecord, ProfileStore, Role};
use serde_json::{Value, json};
use tokio::sync::mpsc::unbounded_channel;
use tokio_util::sync::CancellationToken;

use super::Agent;
use crate::confirmation::{ConfirmFuture, ConfirmationAnswer, ConfirmationRequest, Confirmer};
use crate::error::AgentError;
use crate::events::TurnOutcome;
use crate::settings::TurnSettings;
use crate::test_support::{FakeConfirmer, agent_with_tools, mock_client, now, settings};
use crate::tools::registry::ToolRegistry;

pub(super) async fn send(agent: &mut Agent, text: &str) -> Result<TurnOutcome, AgentError> {
    let (sender, _receiver) = unbounded_channel();
    agent
        .send(text, &settings(), &sender, &CancellationToken::new())
        .await
}

pub(super) fn stored_roles(store: &Mutex<ProfileStore>) -> Vec<Role> {
    let store = store.lock().expect("verrou libre");
    let conversation = store
        .current_conversation()
        .expect("conversation lue")
        .expect("conversation ouverte");
    let context = store.request_context(conversation).expect("contexte lu");
    context
        .messages
        .iter()
        .map(|message| message.role)
        .collect()
}

pub(super) fn monthly_spend(store: &Mutex<ProfileStore>) -> MicroUsd {
    let store = store.lock().expect("verrou libre");
    store
        .monthly_spend(BillingMonth::containing(now()))
        .expect("dépense lue")
}

pub(super) fn sent_json(mock: &MockHttpClient, index: usize) -> Value {
    mock.requests()[index].json()
}

pub(super) fn sent_messages(mock: &MockHttpClient, index: usize) -> Vec<Value> {
    sent_json(mock, index)["messages"]
        .as_array()
        .expect("messages")
        .clone()
}

/// Réponse de Claude qui appelle les outils `calls` (identifiant, nom, entrée).
pub(super) fn calling(calls: &[(&str, &str, Value)], stop_reason: &str) -> BetaMessage {
    let content: Vec<Value> = calls
        .iter()
        .map(|(id, name, input)| json!({ "type": "tool_use", "id": id, "name": name, "input": input }))
        .collect();
    serde_json::from_value(json!({
        "id": "msg_tools", "type": "message", "role": "assistant",
        "model": "claude-opus-5-5", "content": content,
        "stop_reason": stop_reason, "stop_sequence": null,
        "usage": { "input_tokens": 1_000, "output_tokens": 100 }
    }))
    .expect("message valide")
}

pub(super) fn remember_call(content: &str) -> BetaMessage {
    calling(
        &[("toolu_1", "remember", json!({ "content": content }))],
        "tool_use",
    )
}

pub(super) fn tool_agent(
    mock: &MockHttpClient,
    confirmer: Arc<dyn Confirmer>,
) -> (Agent, Arc<Mutex<ProfileStore>>) {
    let tools = ToolRegistry::standard().expect("registre standard");
    agent_with_tools(mock_client(mock), tools, confirmer)
}

pub(super) async fn send_with(
    agent: &mut Agent,
    settings: &TurnSettings,
) -> Result<TurnOutcome, AgentError> {
    let (sender, _receiver) = unbounded_channel();
    agent
        .send("Retiens ça", settings, &sender, &CancellationToken::new())
        .await
}

/// Blocs de résultat du dernier message envoyé dans la requête `index`.
pub(super) fn sent_results(mock: &MockHttpClient, index: usize) -> Vec<Value> {
    let json = sent_json(mock, index);
    let last = json["messages"]
        .as_array()
        .expect("messages")
        .last()
        .cloned();
    last.expect("dernier message")["content"]
        .as_array()
        .expect("blocs")
        .clone()
}

pub(super) fn memory_count(store: &Mutex<ProfileStore>) -> usize {
    let store = store.lock().expect("verrou libre");
    store.search_memories("thé", 10).expect("recherche").len()
}

pub(super) fn approving() -> Arc<FakeConfirmer> {
    Arc::new(FakeConfirmer::answering(ConfirmationAnswer::Approved))
}

/// Confirmateur qui déclenche l'arrêt d'urgence pendant la question, sans jamais répondre.
pub(super) struct CancellingConfirmer(pub(super) CancellationToken);

impl Confirmer for CancellingConfirmer {
    fn confirm<'a>(&'a self, _request: &'a ConfirmationRequest) -> ConfirmFuture<'a> {
        self.0.cancel();
        Box::pin(std::future::pending())
    }
}

/// Journal d'audit, de l'entrée la plus ancienne à la plus récente.
pub(super) fn audit_records(store: &Mutex<ProfileStore>) -> Vec<AuditRecord> {
    let store = store.lock().expect("verrou libre");
    let mut records = store.audit_log(100).expect("journal relu");
    records.reverse();
    records
}
