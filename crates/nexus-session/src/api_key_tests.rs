//! Tests de la clé d'API : réglée sans profil ni PIN, et jamais renvoyée.

use secrecy::SecretString;
use serde::Serialize;

use crate::error::SessionError;
use crate::ipc::IpcError;
use crate::test_support::{KEY, harness, pin, unlocked_harness};

const OTHER_KEY: &str = "sk-ant-AUTRE-0123456789";

fn key(text: &str) -> SecretString {
    SecretString::from(text)
}

#[tokio::test]
async fn should_save_key_without_profile_when_none_saved_yet() {
    // Arrange
    let harness = harness();

    // Act
    harness
        .core
        .set_api_key(key(KEY))
        .await
        .expect("clé enregistrée");

    // Assert
    let status = harness.core.api_key_status().await.expect("état lu");
    assert!(status.configured);
}

#[tokio::test]
async fn should_replace_key_without_profile_when_a_profile_has_a_pin() {
    // Arrange
    let harness = harness();
    harness
        .core
        .create_profile("maman", "Maman", pin())
        .await
        .expect("profil créé");
    harness
        .core
        .set_api_key(key(KEY))
        .await
        .expect("clé enregistrée");

    // Act
    let replaced = harness.core.set_api_key(key(OTHER_KEY)).await;

    // Assert
    assert!(replaced.is_ok());
}

#[tokio::test]
async fn should_forget_key_when_deleted() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    harness.core.delete_api_key().await.expect("clé supprimée");

    // Assert
    let status = harness.core.api_key_status().await.expect("état lu");
    assert!(!status.configured);
}

#[tokio::test]
async fn should_refuse_key_when_malformed() {
    // Arrange
    let harness = harness();

    // Act
    let saved = harness.core.set_api_key(key("mot-de-passe")).await;

    // Assert
    assert!(matches!(saved, Err(SessionError::InvalidApiKeyFormat)));
}

#[tokio::test]
async fn should_recreate_agent_when_key_replaced() {
    // Arrange
    let harness = unlocked_harness().await;
    harness
        .mock
        .push_message_stream(crate::test_support::reply("Bonjour"));
    let (sink, _received) = crate::test_support::recording_sink();
    harness
        .core
        .send_message("Bonjour", sink)
        .await
        .expect("tour terminé");

    // Act
    harness
        .core
        .set_api_key(key(OTHER_KEY))
        .await
        .expect("clé remplacée");

    // Assert
    let session = harness.core.active().await.expect("session");
    assert!(session.agent.lock().await.is_none());
}

/// JSON et `Debug` de `result`, tel que l'interface ou un journal le verrait.
fn shown<T: Serialize + std::fmt::Debug>(result: Result<T, SessionError>) -> String {
    let debug = format!("{result:?}");
    let json = match result {
        Ok(value) => serde_json::to_string(&value),
        Err(error) => serde_json::to_string(&IpcError::from(error)),
    };
    format!("{debug}{}", json.expect("réponse sérialisée"))
}

#[tokio::test]
async fn should_never_return_key_when_any_key_operation_answers() {
    // Arrange
    let harness = unlocked_harness().await;
    let core = &harness.core;

    // Act
    let answers = [
        shown(core.api_key_status().await),
        shown(core.set_api_key(key(OTHER_KEY)).await),
        shown(core.set_api_key(key("sk-ant-TEMOIN court")).await),
        shown(core.delete_api_key().await),
        shown(core.api_key_status().await),
    ];

    // Assert
    for answer in answers {
        assert!(
            !answer.contains("TEMOIN") && !answer.contains("AUTRE"),
            "{answer}"
        );
    }
}
