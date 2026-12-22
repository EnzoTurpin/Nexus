//! Outils des tests de la session : application sur un dossier temporaire, faux serveur de
//! l'API et trousseau en mémoire.

use std::sync::{Arc, Mutex};

use jiff::Timestamp;
use nexus_agent::test_util::{BetaMessage, MockHttpClient};
use nexus_agent::{Agent, Computer};
use nexus_core::{Clock, FixedClock};
use secrecy::SecretString;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::broker::EventSink;
use crate::core::{AgentFactory, AppCore};
use crate::ipc::TurnEventDto;
use crate::vault::tests::memory_vault;

pub(crate) const PIN: &str = "4821";
pub(crate) const KEY: &str = "sk-ant-TEMOIN-0123456789";

pub(crate) struct Harness {
    pub(crate) core: Arc<AppCore>,
    pub(crate) mock: MockHttpClient,
    _dir: TempDir,
}

pub(crate) fn now() -> Timestamp {
    "2026-12-20T10:00:00Z".parse().expect("instant valide")
}

/// Application vide, branchée sur un faux serveur de l'API.
pub(crate) fn harness() -> Harness {
    harness_at(Arc::new(FixedClock::new(now())))
}

/// Application vide, à l'heure de `clock`.
fn harness_at(clock: Arc<dyn Clock>) -> Harness {
    let dir = tempfile::tempdir().expect("dossier temporaire");
    let mock = MockHttpClient::new();
    let server = mock.clone();
    let factory: AgentFactory = Arc::new(move |_key, store, clock, confirmer, settings| {
        Agent::with_mock(
            &server,
            store,
            clock,
            confirmer,
            settings,
            &Computer::none(),
        )
    });
    let core = AppCore::open(dir.path(), memory_vault(), clock, factory).expect("application");
    Harness {
        core: Arc::new(core),
        mock,
        _dir: dir,
    }
}

pub(crate) fn pin() -> Option<SecretString> {
    Some(SecretString::from(PIN))
}

/// Application avec le profil `melvyn` (PIN [`PIN`]) déverrouillé et une clé enregistrée.
pub(crate) async fn unlocked_harness() -> Harness {
    unlocked_harness_at(Arc::new(FixedClock::new(now()))).await
}

/// Comme [`unlocked_harness`], à l'heure de `clock`.
pub(crate) async fn unlocked_harness_at(clock: Arc<dyn Clock>) -> Harness {
    let harness = harness_at(clock);
    harness
        .core
        .set_api_key(SecretString::from(KEY))
        .await
        .expect("clé enregistrée");
    harness
        .core
        .create_profile("melvyn", "Melvyn", pin())
        .await
        .expect("profil créé");
    harness
        .core
        .unlock_profile("melvyn", pin())
        .await
        .expect("profil déverrouillé");
    harness
}

/// Destinataire qui garde les événements reçus, sérialisés.
pub(crate) fn recording_sink() -> (EventSink, Arc<Mutex<Vec<Value>>>) {
    let received = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&received);
    let sink: EventSink = Arc::new(move |event: TurnEventDto| {
        let json = serde_json::to_value(event).expect("événement sérialisé");
        kept.lock().expect("verrou libre").push(json);
    });
    (sink, received)
}

/// Réponse de Claude avec `text`.
pub(crate) fn reply(text: &str) -> BetaMessage {
    message(json!([{ "type": "text", "text": text }]), "end_turn")
}

/// Réponse de Claude qui demande à retenir `content`.
pub(crate) fn remember_call(content: &str) -> BetaMessage {
    message(
        json!([{ "type": "tool_use", "id": "toolu_1", "name": "remember",
                 "input": { "content": content } }]),
        "tool_use",
    )
}

fn message(content: Value, stop_reason: &str) -> BetaMessage {
    serde_json::from_value(json!({
        "id": "msg_test", "type": "message", "role": "assistant",
        "model": "claude-opus-5-5", "content": content,
        "stop_reason": stop_reason, "stop_sequence": null,
        "usage": { "input_tokens": 1_000, "output_tokens": 100 }
    }))
    .expect("message valide")
}
