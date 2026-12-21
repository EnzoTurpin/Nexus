//! Tests de la consommation du mois montrée dans les réglages.

use secrecy::SecretString;

use crate::error::SessionError;
use crate::ipc::{BudgetStatusDto, ProfileSettingsInput};
use crate::test_support::{harness, pin, recording_sink, reply, unlocked_harness};

fn with_budget(micros: u64) -> ProfileSettingsInput {
    ProfileSettingsInput {
        display_name: "Melvyn".to_owned(),
        autonomy: "cautious".to_owned(),
        capabilities: Vec::new(),
        monthly_budget_micros: Some(micros),
    }
}

#[tokio::test]
async fn should_refuse_usage_when_no_profile_unlocked() {
    // Arrange
    let harness = harness();

    // Act
    let usage = harness.core.monthly_usage().await;

    // Assert
    assert!(matches!(usage, Err(SessionError::NoActiveProfile)));
}

#[tokio::test]
async fn should_report_no_spend_and_no_budget_when_profile_is_new() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let usage = harness
        .core
        .monthly_usage()
        .await
        .expect("consommation lue");

    // Assert
    assert_eq!(
        (
            usage.year,
            usage.month,
            usage.spent_micros,
            usage.budget_micros
        ),
        (2026, 12, 0, None)
    );
}

#[tokio::test]
async fn should_count_spend_when_a_turn_has_ended() {
    // Arrange
    let harness = unlocked_harness().await;
    harness.mock.push_message_stream(reply("Salut Melvyn !"));
    let (sink, _received) = recording_sink();
    harness
        .core
        .send_message("Bonjour", sink)
        .await
        .expect("tour terminé");

    // Act
    let usage = harness
        .core
        .monthly_usage()
        .await
        .expect("consommation lue");

    // Assert
    assert_ne!(usage.spent_micros, 0);
}

#[tokio::test]
async fn should_report_budget_when_settings_set_one() {
    // Arrange
    let harness = unlocked_harness().await;
    harness
        .core
        .update_profile_settings(pin(), with_budget(5_000_000))
        .await
        .expect("réglages enregistrés");

    // Act
    let usage = harness
        .core
        .monthly_usage()
        .await
        .expect("consommation lue");

    // Assert
    assert_eq!(
        (usage.budget_micros, usage.status),
        (Some(5_000_000), BudgetStatusDto::Under)
    );
}

#[tokio::test]
async fn should_refuse_usage_when_profile_was_locked() {
    // Arrange
    let harness = unlocked_harness().await;
    harness
        .core
        .lock_profile()
        .await
        .expect("profil verrouillé");

    // Act
    let usage = harness.core.monthly_usage().await;

    // Assert
    assert!(matches!(usage, Err(SessionError::NoActiveProfile)));
}

#[tokio::test]
async fn should_keep_budget_when_pin_is_rejected() {
    // Arrange
    let harness = unlocked_harness().await;
    let rejected = harness
        .core
        .update_profile_settings(Some(SecretString::from("0000")), with_budget(1))
        .await;

    // Act
    let usage = harness
        .core
        .monthly_usage()
        .await
        .expect("consommation lue");

    // Assert
    assert!(rejected.is_err());
    assert_eq!(usage.budget_micros, None);
}
