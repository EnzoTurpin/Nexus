//! Tests des profils : création, déverrouillage, réglages et PIN.

use nexus_core::{Autonomy, Capability, CapabilitySet};
use secrecy::SecretString;

use crate::error::SessionError;
use crate::ipc::ProfileSettingsInput;
use crate::test_support::{harness, pin, unlocked_harness};

fn free_settings() -> ProfileSettingsInput {
    ProfileSettingsInput {
        display_name: "Melvyn".to_owned(),
        autonomy: "free".to_owned(),
        capabilities: vec!["memory".to_owned()],
        monthly_budget_micros: Some(2_000_000),
    }
}

#[tokio::test]
async fn should_list_profile_with_pin_flag_when_created() {
    // Arrange
    let harness = harness();
    harness
        .core
        .create_profile("melvyn", "Melvyn", pin())
        .await
        .expect("profil créé");

    // Act
    let profiles = harness.core.list_profiles().await.expect("profils lus");

    // Assert
    assert_eq!(
        profiles
            .iter()
            .map(|profile| (profile.id.as_str(), profile.has_pin))
            .collect::<Vec<_>>(),
        [("melvyn", true)]
    );
}

#[tokio::test]
async fn should_reject_profile_when_identifier_invalid() {
    // Arrange
    let harness = harness();

    // Act
    let created = harness.core.create_profile("Mel vyn", "Melvyn", None).await;

    // Assert
    assert!(matches!(created, Err(SessionError::InvalidProfileId(_))));
}

#[tokio::test]
async fn should_create_nothing_when_pin_malformed() {
    // Arrange
    let harness = harness();

    // Act
    let created = harness
        .core
        .create_profile("melvyn", "Melvyn", Some(SecretString::from("12")))
        .await;

    // Assert
    assert!(matches!(
        created,
        Err(SessionError::Storage(
            nexus_storage::StorageError::InvalidPin(_)
        ))
    ));
    assert!(harness.core.list_profiles().await.expect("lus").is_empty());
}

#[tokio::test]
async fn should_keep_active_profile_when_other_unlock_fails() {
    // Arrange
    let harness = unlocked_harness().await;
    harness
        .core
        .create_profile("maman", "Maman", Some(SecretString::from("9999")))
        .await
        .expect("profil créé");

    // Act
    let unlocked = harness.core.unlock_profile("maman", pin()).await;

    // Assert
    assert!(matches!(unlocked, Err(SessionError::PinRejected)));
    let active = harness.core.active_profile().await.expect("profil lu");
    assert_eq!(active.expect("profil actif").id, "melvyn");
}

#[tokio::test]
async fn should_refuse_unlock_when_pin_wrong() {
    // Arrange
    let harness = harness();
    harness
        .core
        .create_profile("melvyn", "Melvyn", pin())
        .await
        .expect("profil créé");

    // Act
    let unlocked = harness
        .core
        .unlock_profile("melvyn", Some(SecretString::from("0000")))
        .await;

    // Assert
    assert!(matches!(unlocked, Err(SessionError::PinRejected)));
    assert!(harness.core.active_profile().await.expect("lu").is_none());
}

#[tokio::test]
async fn should_make_profile_active_when_pin_correct() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let active = harness.core.active_profile().await.expect("profil lu");

    // Assert
    assert_eq!(active.expect("profil actif").id, "melvyn");
}

#[tokio::test]
async fn should_leave_no_active_profile_when_locked() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    harness
        .core
        .lock_profile()
        .await
        .expect("profil verrouillé");

    // Assert
    assert!(harness.core.active_profile().await.expect("lu").is_none());
}

#[tokio::test]
async fn should_switch_active_profile_when_other_unlocked() {
    // Arrange
    let harness = unlocked_harness().await;
    harness
        .core
        .create_profile("maman", "Maman", None)
        .await
        .expect("profil créé");

    // Act
    harness
        .core
        .unlock_profile("maman", None)
        .await
        .expect("profil déverrouillé");

    // Assert
    let active = harness.core.active_profile().await.expect("profil lu");
    assert_eq!(active.expect("profil actif").id, "maman");
}

#[tokio::test]
async fn should_apply_settings_to_session_when_pin_given() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    harness
        .core
        .update_profile_settings(pin(), free_settings())
        .await
        .expect("réglages changés");

    // Assert
    let session = harness.core.active().await.expect("session");
    let settings = *session.settings.borrow();
    assert_eq!(
        (settings.autonomy, settings.capabilities),
        (
            Autonomy::Free,
            CapabilitySet::empty().with(Capability::Memory)
        )
    );
}

#[tokio::test]
async fn should_refuse_settings_when_capability_has_no_tool() {
    // Arrange
    let harness = unlocked_harness().await;
    let settings = ProfileSettingsInput {
        capabilities: vec!["memory".to_owned(), "screen".to_owned()],
        ..free_settings()
    };

    // Act
    let updated = harness.core.update_profile_settings(pin(), settings).await;

    // Assert
    assert!(matches!(updated, Err(SessionError::UnavailableCapability)));
}

#[tokio::test]
async fn should_refuse_capability_before_pin_when_pin_wrong() {
    // Arrange
    let harness = unlocked_harness().await;
    let settings = ProfileSettingsInput {
        capabilities: vec!["screen".to_owned()],
        ..free_settings()
    };

    // Act
    let updated = harness
        .core
        .update_profile_settings(Some(SecretString::from("0000")), settings)
        .await;

    // Assert
    assert!(matches!(updated, Err(SessionError::UnavailableCapability)));
}

#[tokio::test]
async fn should_refuse_budget_before_pin_when_pin_wrong() {
    // Arrange
    let harness = unlocked_harness().await;
    let settings = ProfileSettingsInput {
        monthly_budget_micros: Some(0),
        ..free_settings()
    };

    // Act
    let updated = harness
        .core
        .update_profile_settings(Some(SecretString::from("0000")), settings)
        .await;

    // Assert
    assert!(matches!(updated, Err(SessionError::InvalidBudget)));
}

#[tokio::test]
async fn should_keep_settings_when_pin_wrong() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let updated = harness
        .core
        .update_profile_settings(Some(SecretString::from("0000")), free_settings())
        .await;

    // Assert
    assert!(matches!(updated, Err(SessionError::PinRejected)));
    let settings = harness.core.profile_settings().await.expect("réglages lus");
    assert_eq!(settings.autonomy, "cautious");
}

#[tokio::test]
async fn should_refuse_reset_when_target_is_active_profile() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let reset = harness.core.reset_pin("melvyn", pin()).await;

    // Assert
    assert!(matches!(reset, Err(SessionError::CannotResetOwnPin)));
}

#[tokio::test]
async fn should_show_trace_to_target_when_its_pin_reset() {
    // Arrange
    let harness = unlocked_harness().await;
    harness
        .core
        .create_profile("maman", "Maman", Some(SecretString::from("9999")))
        .await
        .expect("profil créé");
    harness
        .core
        .reset_pin("maman", pin())
        .await
        .expect("PIN réinitialisé");

    // Act
    let maman = harness
        .core
        .unlock_profile("maman", None)
        .await
        .expect("profil déverrouillé sans PIN");

    // Assert
    assert_eq!(
        maman
            .pin_resets
            .iter()
            .map(|reset| reset.reset_by.as_str())
            .collect::<Vec<_>>(),
        ["melvyn"]
    );
}

#[tokio::test]
async fn should_require_new_pin_when_pin_changed() {
    // Arrange
    let harness = unlocked_harness().await;
    harness
        .core
        .set_pin(pin(), SecretString::from("13579"))
        .await
        .expect("PIN changé");

    // Act
    let unlocked = harness.core.unlock_profile("melvyn", pin()).await;

    // Assert
    assert!(matches!(unlocked, Err(SessionError::PinRejected)));
}

#[tokio::test]
async fn should_open_without_pin_when_pin_cleared() {
    // Arrange
    let harness = unlocked_harness().await;
    harness.core.clear_pin(pin()).await.expect("PIN retiré");

    // Act
    let profiles = harness.core.list_profiles().await.expect("profils lus");

    // Assert
    assert!(!profiles[0].has_pin);
}
