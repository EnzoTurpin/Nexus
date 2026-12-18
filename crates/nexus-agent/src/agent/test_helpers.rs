//! Outils des tests de l'agent : envoi d'un tour et lecture de ce qui a été enregistré ou envoyé.

use std::sync::Mutex;

use anthropic::transport::mock::MockHttpClient;
use nexus_core::{BillingMonth, MicroUsd};
use nexus_storage::{ProfileStore, Role};
use serde_json::Value;
use tokio::sync::mpsc::unbounded_channel;
use tokio_util::sync::CancellationToken;

use super::Agent;
use crate::error::AgentError;
use crate::events::TurnOutcome;
use crate::test_support::{now, settings};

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
