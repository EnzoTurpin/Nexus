//! Tests des applications bloquées, sur une fausse liste d'applications installées.

use std::sync::{Arc, Mutex};

use nexus_agent::{CancellationToken, LaunchError, OpenableApp, SecretString};

use crate::apps::{AppCatalog, AppCatalogError, AppSource, InstalledApp, app_launcher};
use crate::error::SessionError;
use crate::ipc::ApplicationDto;
use crate::test_support::{Harness, harness, pin, unlocked_harness};

/// PC dont les applications portent ces noms ; l'identifiant est le nom en minuscules.
struct FakePc(Vec<&'static str>, Arc<Mutex<Vec<String>>>);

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

    fn open(&self, app: &InstalledApp, _cancel: &CancellationToken) -> Result<(), LaunchError> {
        self.1.lock().expect("verrou libre").push(app.id.clone());
        Ok(())
    }
}

struct RefusingPc;

impl AppCatalog for RefusingPc {
    fn installed(&self) -> Result<Vec<InstalledApp>, AppCatalogError> {
        Err(AppCatalogError)
    }

    fn open(&self, _app: &InstalledApp, _cancel: &CancellationToken) -> Result<(), LaunchError> {
        Err(LaunchError::Unavailable)
    }
}

fn pc(names: &[&'static str]) -> Arc<dyn AppCatalog> {
    Arc::new(FakePc(names.to_vec(), Arc::default()))
}

async fn block(
    harness: &Harness,
    catalog: Arc<dyn AppCatalog>,
    pin: Option<SecretString>,
    ids: &[&str],
) -> Result<Vec<ApplicationDto>, SessionError> {
    let ids = ids.iter().map(|id| (*id).to_owned()).collect();
    harness
        .core
        .set_blocked_applications(catalog, pin, ids)
        .await
}

/// Nom, blocage et présence de chaque application.
fn summary(apps: &[ApplicationDto]) -> Vec<(&str, bool, bool)> {
    apps.iter()
        .map(|app| (app.name.as_str(), app.selected, app.available))
        .collect()
}

/// Erreur d'un refus ; `ApplicationDto` n'a pas de `Debug`, donc pas de `expect_err`.
fn refusal<T>(result: Result<T, SessionError>) -> Option<SessionError> {
    result.err()
}

#[tokio::test]
async fn should_block_nothing_when_profile_is_new() {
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
async fn should_mark_app_blocked_when_chosen() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let apps = block(&harness, pc(&["Calc", "Spotify"]), pin(), &["spotify"])
        .await
        .expect("liste enregistrée");

    // Assert
    assert_eq!(
        summary(&apps),
        [("Calc", false, true), ("Spotify", true, true)]
    );
}

#[tokio::test]
async fn should_block_nothing_when_app_is_allowed_for_control() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let controlled = harness
        .core
        .set_controlled_applications(pc(&["Paint"]), pin(), vec!["paint".to_owned()])
        .await
        .expect("liste enregistrée");

    // Assert
    let blocked = harness.core.applications(pc(&["Paint"])).await;
    assert_eq!(summary(&controlled), [("Paint", true, true)]);
    assert_eq!(
        summary(&blocked.expect("liste lue")),
        [("Paint", false, true)]
    );
}

#[tokio::test]
async fn should_not_offer_app_for_control_when_it_is_only_openable() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let apps = harness
        .core
        .controllable_applications(pc(&["Paint", "KeePass"]))
        .await
        .expect("liste lue");

    // Assert
    assert_eq!(summary(&apps), [("Paint", false, true)]);
}

async fn allow(
    harness: &Harness,
    names: &[&'static str],
    ids: &[&str],
) -> Result<Vec<ApplicationDto>, SessionError> {
    let ids = ids.iter().map(|id| (*id).to_owned()).collect();
    harness
        .core
        .set_controlled_applications(pc(names), pin(), ids)
        .await
}

#[tokio::test]
async fn should_refuse_control_when_filter_excludes_app() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let refused = refusal(allow(&harness, &["KeePass"], &["keepass"]).await);

    // Assert
    assert!(matches!(refused, Some(SessionError::UnknownApplication)));
}

#[tokio::test]
async fn should_forget_permission_when_app_is_no_longer_offered() {
    // Arrange
    let harness = unlocked_harness().await;
    allow(&harness, &["Paint", "Calc"], &["paint", "calc"])
        .await
        .expect("liste enregistrée");
    let without_paint = allow(&harness, &["Calc"], &["paint", "calc"])
        .await
        .expect("liste enregistrée");

    // Act
    let back = harness
        .core
        .controllable_applications(pc(&["Paint", "Calc"]))
        .await
        .expect("liste lue");

    // Assert
    assert_eq!(summary(&without_paint), [("Calc", true, true)]);
    assert_eq!(
        summary(&back),
        [("Calc", true, true), ("Paint", false, true)]
    );
}

#[tokio::test]
async fn should_not_share_permissions_when_another_profile_opens() {
    // Arrange
    let harness = unlocked_harness().await;
    allow(&harness, &["Paint"], &["paint"])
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
        .controllable_applications(pc(&["Paint"]))
        .await
        .expect("liste lue");

    // Assert
    assert_eq!(summary(&apps), [("Paint", false, true)]);
}

#[tokio::test]
async fn should_refuse_control_when_pin_is_wrong() {
    // Arrange
    let harness = unlocked_harness().await;
    let wrong = Some(SecretString::from("0000"));

    // Act
    let refused = harness
        .core
        .set_controlled_applications(pc(&["Paint"]), wrong, vec!["paint".to_owned()])
        .await;

    // Assert
    let kept = harness
        .core
        .controllable_applications(pc(&["Paint"]))
        .await
        .expect("liste lue");
    assert!(matches!(refusal(refused), Some(SessionError::PinRejected)));
    assert_eq!(summary(&kept), [("Paint", false, true)]);
}

#[tokio::test]
async fn should_refuse_change_when_pin_is_wrong() {
    // Arrange
    let harness = unlocked_harness().await;
    let wrong = Some(SecretString::from("0000"));

    // Act
    let refused = refusal(block(&harness, pc(&["Spotify"]), wrong, &["spotify"]).await);

    // Assert
    assert!(matches!(refused, Some(SessionError::PinRejected)));
}

#[tokio::test]
async fn should_keep_previous_list_when_change_refused() {
    // Arrange
    let harness = unlocked_harness().await;
    let wrong = Some(SecretString::from("0000"));
    let refused = refusal(block(&harness, pc(&["Spotify"]), wrong, &["spotify"]).await);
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
    let refused = refusal(block(&harness, pc(&["cmd"]), pin(), &["cmd"]).await);

    // Assert
    assert!(matches!(refused, Some(SessionError::UnknownApplication)));
}

#[tokio::test]
async fn should_keep_blocked_app_when_uninstalled_since() {
    // Arrange
    let harness = unlocked_harness().await;
    block(&harness, pc(&["Calc", "Spotify"]), pin(), &["spotify"])
        .await
        .expect("liste enregistrée");

    // Act
    let apps = block(&harness, pc(&["Calc"]), pin(), &["calc", "spotify"])
        .await
        .expect("liste enregistrée");

    // Assert
    assert_eq!(
        summary(&apps),
        [("Calc", true, true), ("Spotify", true, false)]
    );
}

#[tokio::test]
async fn should_not_share_blocked_apps_when_another_profile_opens() {
    // Arrange
    let harness = unlocked_harness().await;
    block(&harness, pc(&["Spotify"]), pin(), &["spotify"])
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
async fn should_not_count_pin_attempt_when_list_is_refused() {
    // Arrange
    let harness = unlocked_harness().await;
    let wrong = || Some(SecretString::from("0000"));
    for _ in 0..10 {
        let refused = refusal(block(&harness, pc(&[]), wrong(), &["inconnue"]).await);
        assert!(matches!(refused, Some(SessionError::UnknownApplication)));
    }

    // Act
    let apps = block(&harness, pc(&["Spotify"]), pin(), &["spotify"]).await;

    // Assert
    assert!(apps.is_ok());
}

#[tokio::test]
async fn should_forget_missing_app_when_unchecked() {
    // Arrange
    let harness = unlocked_harness().await;
    block(&harness, pc(&["Spotify"]), pin(), &["spotify"])
        .await
        .expect("liste enregistrée");

    // Act
    let apps = block(&harness, pc(&[]), pin(), &[])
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

        fn open(
            &self,
            _app: &InstalledApp,
            _cancel: &CancellationToken,
        ) -> Result<(), LaunchError> {
            Err(LaunchError::Unavailable)
        }
    }
    let harness = unlocked_harness().await;

    // Act
    let apps = harness.core.applications(Arc::new(SharedId)).await;

    // Assert
    assert!(apps.expect("liste lue").is_empty());
}

#[test]
fn should_open_installed_app_when_launcher_asked() {
    // Arrange
    let opened = Arc::new(Mutex::new(Vec::new()));
    let launcher = app_launcher(Arc::new(FakePc(vec!["Spotify"], Arc::clone(&opened))));
    let spotify = launcher.openable().expect("liste lue").remove(0);

    // Act
    let result = launcher.open(&spotify, &CancellationToken::new());

    // Assert
    assert_eq!(result, Ok(()));
    assert_eq!(*opened.lock().expect("verrou libre"), ["spotify"]);
}

#[test]
fn should_open_nothing_when_filter_excludes_app() {
    // Arrange
    let opened = Arc::new(Mutex::new(Vec::new()));
    let launcher = app_launcher(Arc::new(FakePc(vec!["cmd"], Arc::clone(&opened))));
    let forged = OpenableApp {
        id: "cmd".to_owned(),
        name: "cmd".to_owned(),
        opens: "cmd.exe".to_owned(),
    };

    // Act
    let result = launcher.open(&forged, &CancellationToken::new());

    // Assert
    assert_eq!(result, Err(LaunchError::NotFound));
    assert!(opened.lock().expect("verrou libre").is_empty());
}

#[test]
fn should_open_nothing_when_app_changed_since_shown() {
    // Arrange
    let opened = Arc::new(Mutex::new(Vec::new()));
    let launcher = app_launcher(Arc::new(FakePc(vec!["Spotify"], Arc::clone(&opened))));
    let mut shown = launcher.openable().expect("liste lue").remove(0);
    shown.opens = "autre.exe".to_owned();

    // Act
    let result = launcher.open(&shown, &CancellationToken::new());

    // Assert
    assert_eq!(result, Err(LaunchError::NotFound));
    assert!(opened.lock().expect("verrou libre").is_empty());
}
