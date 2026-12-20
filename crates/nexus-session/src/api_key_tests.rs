//! Tests de la clé d'API : saisie au premier lancement, PIN ensuite, et jamais renvoyée.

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
        .set_api_key(key(KEY), None)
        .await
        .expect("clé enregistrée");

    // Assert
    let status = harness.core.api_key_status().await.expect("état lu");
    assert!(status.configured);
}

#[tokio::test]
async fn should_refuse_replacing_key_when_no_profile_unlocked() {
    // Arrange
    let harness = harness();
    harness
        .core
        .set_api_key(key(KEY), None)
        .await
        .expect("clé enregistrée");

    // Act
    let replaced = harness.core.set_api_key(key(OTHER_KEY), None).await;

    // Assert
    assert!(matches!(replaced, Err(SessionError::NoActiveProfile)));
}

#[tokio::test]
async fn should_refuse_replacing_key_when_pin_wrong() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let replaced = harness
        .core
        .set_api_key(key(OTHER_KEY), Some(key("0000")))
        .await;

    // Assert
    assert!(matches!(replaced, Err(SessionError::PinRejected)));
}

#[tokio::test]
async fn should_forget_key_when_deleted_with_pin() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    harness
        .core
        .delete_api_key(pin())
        .await
        .expect("clé supprimée");

    // Assert
    let status = harness.core.api_key_status().await.expect("état lu");
    assert!(!status.configured);
}

#[tokio::test]
async fn should_refuse_key_when_malformed() {
    // Arrange
    let harness = harness();

    // Act
    let saved = harness.core.set_api_key(key("mot-de-passe"), None).await;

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
        .set_api_key(key(OTHER_KEY), pin())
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
        shown(core.set_api_key(key(OTHER_KEY), pin()).await),
        shown(core.set_api_key(key(KEY), Some(key("0000"))).await),
        shown(core.set_api_key(key("sk-ant-TEMOIN court"), pin()).await),
        shown(core.delete_api_key(Some(key("0000"))).await),
        shown(core.delete_api_key(pin()).await),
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
