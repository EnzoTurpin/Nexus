//! Tests des applications autorisées, sur une fausse liste d'applications installées.

use std::sync::Arc;

use nexus_agent::SecretString;

use crate::apps::{AppCatalog, AppCatalogError, AppSource, InstalledApp, MAX_ALLOWED_APPS};
use crate::error::SessionError;
use crate::ipc::ApplicationDto;
use crate::test_support::{Harness, harness, pin, unlocked_harness};

/// PC dont les applications portent ces noms ; l'identifiant est le nom en minuscules.
struct FakePc(Vec<&'static str>);

impl AppCatalog for FakePc {
    fn installed(&self) -> Result<Vec<InstalledApp>, AppCatalogError> {
        Ok(self
            .0
            .iter()
            .map(|name| InstalledApp {
                id: name.to_lowercase(),
                name: (*name).to_owned(),
                source: AppSource::Shortcut {
                    target: format!(r"C:\Apps\{name}.exe"),
                    has_arguments: false,
                },
            })
            .collect())
    }
}

struct RefusingPc;

impl AppCatalog for RefusingPc {
    fn installed(&self) -> Result<Vec<InstalledApp>, AppCatalogError> {
        Err(AppCatalogError)
    }
}

fn pc(names: &[&'static str]) -> Arc<dyn AppCatalog> {
    Arc::new(FakePc(names.to_vec()))
}

async fn allow(
    harness: &Harness,
    catalog: Arc<dyn AppCatalog>,
    pin: Option<SecretString>,
    ids: &[&str],
) -> Result<Vec<ApplicationDto>, SessionError> {
    let ids = ids.iter().map(|id| (*id).to_owned()).collect();
    harness
        .core
        .set_allowed_applications(catalog, pin, ids)
        .await
}

/// Nom, autorisation et présence de chaque application.
fn summary(apps: &[ApplicationDto]) -> Vec<(&str, bool, bool)> {
    apps.iter()
        .map(|app| (app.name.as_str(), app.allowed, app.available))
        .collect()
}

/// Erreur d'un refus ; `ApplicationDto` n'a pas de `Debug`, donc pas de `expect_err`.
fn refusal<T>(result: Result<T, SessionError>) -> Option<SessionError> {
    result.err()
}

#[tokio::test]
async fn should_allow_nothing_when_profile_is_new() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let apps = harness
        .core
        .applications(pc(&["Spotify", "cmd"]))
        .await
        .expect("liste lue");

    // Assert
    assert_eq!(summary(&apps), [("Spotify", false, true)]);
}

#[tokio::test]
async fn should_mark_app_allowed_when_chosen() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let apps = allow(&harness, pc(&["Calc", "Spotify"]), pin(), &["spotify"])
        .await
        .expect("liste enregistrée");

    // Assert
    assert_eq!(
        summary(&apps),
        [("Calc", false, true), ("Spotify", true, true)]
    );
}

#[tokio::test]
async fn should_refuse_change_when_pin_is_wrong() {
    // Arrange
    let harness = unlocked_harness().await;
    let wrong = Some(SecretString::from("0000"));

    // Act
    let refused = refusal(allow(&harness, pc(&["Spotify"]), wrong, &["spotify"]).await);

    // Assert
    assert!(matches!(refused, Some(SessionError::PinRejected)));
}

#[tokio::test]
async fn should_keep_previous_list_when_change_refused() {
    // Arrange
    let harness = unlocked_harness().await;
    let wrong = Some(SecretString::from("0000"));
    let refused = refusal(allow(&harness, pc(&["Spotify"]), wrong, &["spotify"]).await);
    assert!(refused.is_some());

    // Act
    let apps = harness
        .core
        .applications(pc(&["Spotify"]))
        .await
        .expect("liste lue");

    // Assert
    assert_eq!(summary(&apps), [("Spotify", false, true)]);
}

#[tokio::test]
async fn should_refuse_app_when_filter_excludes_it() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let refused = refusal(allow(&harness, pc(&["cmd"]), pin(), &["cmd"]).await);

    // Assert
    assert!(matches!(refused, Some(SessionError::UnknownApplication)));
}

#[tokio::test]
async fn should_refuse_list_when_too_long() {
    // Arrange
    let harness = unlocked_harness().await;
    let ids: Vec<String> = (0..=MAX_ALLOWED_APPS).map(|id| id.to_string()).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();

    // Act
    let refused = refusal(allow(&harness, pc(&[]), pin(), &ids).await);

    // Assert
    assert!(matches!(refused, Some(SessionError::TooManyApplications)));
}

#[tokio::test]
async fn should_keep_allowed_app_when_uninstalled_since() {
    // Arrange
    let harness = unlocked_harness().await;
    allow(&harness, pc(&["Calc", "Spotify"]), pin(), &["spotify"])
        .await
        .expect("liste enregistrée");

    // Act
    let apps = allow(&harness, pc(&["Calc"]), pin(), &["calc", "spotify"])
        .await
        .expect("liste enregistrée");

    // Assert
    assert_eq!(
        summary(&apps),
        [("Calc", true, true), ("Spotify", true, false)]
    );
}

#[tokio::test]
async fn should_not_share_allowed_apps_when_another_profile_opens() {
    // Arrange
    let harness = unlocked_harness().await;
    allow(&harness, pc(&["Spotify"]), pin(), &["spotify"])
        .await
        .expect("liste enregistrée");
    harness
        .core
        .create_profile("maman", "Maman", None)
        .await
        .expect("profil créé");
    harness
        .core
        .unlock_profile("maman", None)
        .await
        .expect("profil déverrouillé");

    // Act
    let apps = harness
        .core
        .applications(pc(&["Spotify"]))
        .await
        .expect("liste lue");

    // Assert
    assert_eq!(summary(&apps), [("Spotify", false, true)]);
}

#[tokio::test]
async fn should_refuse_list_when_no_profile_unlocked() {
    // Arrange
    let harness = harness();

    // Act
    let refused = refusal(harness.core.applications(pc(&["Spotify"])).await);

    // Assert
    assert!(matches!(refused, Some(SessionError::NoActiveProfile)));
}

#[tokio::test]
async fn should_report_failure_when_system_refuses_list() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let refused = refusal(harness.core.applications(Arc::new(RefusingPc)).await);

    // Assert
    assert!(matches!(refused, Some(SessionError::AppCatalog(_))));
}

#[tokio::test]
async fn should_accept_list_when_exactly_at_limit() {
    // Arrange
    let harness = unlocked_harness().await;
    let names: Vec<&'static str> = (0..MAX_ALLOWED_APPS)
        .map(|index| &*format!("app{index}").leak())
        .collect();

    // Act
    let apps = allow(&harness, pc(&names), pin(), &names)
        .await
        .expect("liste enregistrée");

    // Assert
    assert_eq!(apps.iter().filter(|app| app.allowed).count(), names.len());
}

#[tokio::test]
async fn should_not_count_pin_attempt_when_list_is_refused() {
    // Arrange
    let harness = unlocked_harness().await;
    let wrong = || Some(SecretString::from("0000"));
    for _ in 0..10 {
        let refused = refusal(allow(&harness, pc(&[]), wrong(), &["inconnue"]).await);
        assert!(matches!(refused, Some(SessionError::UnknownApplication)));
    }

    // Act
    let apps = allow(&harness, pc(&["Spotify"]), pin(), &["spotify"]).await;

    // Assert
    assert!(apps.is_ok());
}

#[tokio::test]
async fn should_forget_missing_app_when_unchecked() {
    // Arrange
    let harness = unlocked_harness().await;
    allow(&harness, pc(&["Spotify"]), pin(), &["spotify"])
        .await
        .expect("liste enregistrée");

    // Act
    let apps = allow(&harness, pc(&[]), pin(), &[])
        .await
        .expect("liste enregistrée");

    // Assert
    assert!(apps.is_empty());
}

#[tokio::test]
async fn should_not_offer_app_when_its_id_is_shared_with_refused_entry() {
    // Arrange
    struct SharedId;
    impl AppCatalog for SharedId {
        fn installed(&self) -> Result<Vec<InstalledApp>, AppCatalogError> {
            let entry = |program: &str| InstalledApp {
                id: "partagé".to_owned(),
                name: "Jeu".to_owned(),
                source: AppSource::Shortcut {
                    target: format!(r"C:\Apps\{program}.exe"),
                    has_arguments: false,
                },
            };
            Ok(vec![entry("cmd"), entry("jeu")])
        }
    }
    let harness = unlocked_harness().await;

    // Act
    let apps = harness.core.applications(Arc::new(SharedId)).await;

    // Assert
    assert!(apps.expect("liste lue").is_empty());
}
