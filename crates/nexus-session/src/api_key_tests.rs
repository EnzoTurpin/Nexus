//! Tests de la clé d'API : réglée sans profil ni PIN, et jamais renvoyée.

use std::time::Duration;

use secrecy::SecretString;
use serde::Serialize;

use crate::error::SessionError;
use crate::ipc::IpcError;
use crate::test_support::{KEY, harness, pin, unlocked_harness};

const OTHER_KEY: &str = "sk-ant-AUTRE-0123456789";

fn key(text: &str) -> SecretString {
    SecretString::from(text)
}

/// Application avec une clé enregistrée et aucun profil ouvert.
async fn keyed_harness() -> crate::test_support::Harness {
    let harness = harness();
    harness
        .core
        .set_api_key(key(KEY))
        .await
        .expect("clé enregistrée");
    harness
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
    let harness = keyed_harness().await;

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
async fn should_refuse_key_replacement_when_profile_open() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let replaced = harness.core.set_api_key(key(OTHER_KEY)).await;

    // Assert
    assert!(matches!(replaced, Err(SessionError::ProfileOpen)));
}

#[tokio::test]
async fn should_keep_key_when_deletion_refused_because_profile_open() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let deleted = harness.core.delete_api_key().await;

    // Assert
    let status = harness.core.api_key_status().await.expect("état lu");
    assert_eq!(
        (
            matches!(deleted, Err(SessionError::ProfileOpen)),
            status.configured
        ),
        (true, true)
    );
}

#[tokio::test]
async fn should_accept_key_change_when_profile_locked_again() {
    // Arrange
    let harness = unlocked_harness().await;
    harness
        .core
        .lock_profile()
        .await
        .expect("profil verrouillé");

    // Act
    let replaced = harness.core.set_api_key(key(OTHER_KEY)).await;

    // Assert
    assert!(replaced.is_ok());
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
    let harness = keyed_harness().await;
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

#[tokio::test]
async fn should_free_profiles_when_keyring_does_not_answer() {
    // Arrange
    let harness = harness();
    let (answer, silence) = std::sync::mpsc::channel::<()>();
    let stuck = move || {
        assert!(silence.recv().is_err());
        Ok(())
    };

    // Act
    let changed = harness.core.change_key(Duration::from_millis(20), stuck);
    let result = changed.await;

    // Assert
    assert!(matches!(result, Err(SessionError::KeyringUnavailable)));
    assert!(harness.core.session.try_lock().is_ok());
    drop(answer);
}

#[tokio::test]
async fn should_not_overtake_stuck_write_when_key_changes_again() {
    // Arrange
    let harness = harness();
    let (answer, silence) = std::sync::mpsc::channel::<()>();
    let stuck = move || {
        assert!(silence.recv().is_err());
        Ok(())
    };
    let first = harness.core.change_key(Duration::from_millis(20), stuck);
    assert!(first.await.is_err());

    // Act
    let second = harness
        .core
        .change_key(Duration::from_millis(20), || Ok(()));
    let overtaking = second.await;
    drop(answer);
    let third = harness.core.change_key(Duration::from_secs(5), || Ok(()));

    // Assert
    assert!(matches!(overtaking, Err(SessionError::KeyringUnavailable)));
    third.await.expect("écriture suivante");
}
