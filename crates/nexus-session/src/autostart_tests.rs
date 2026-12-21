//! Tests du démarrage avec Windows, avec une fausse inscription en mémoire.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::autostart::{Autostart, AutostartError};
use crate::error::SessionError;
use crate::ipc::AutostartStatus;
use crate::test_support::harness;

struct FakeWindows {
    available: bool,
    refuse: AtomicBool,
    enabled: AtomicBool,
}

impl FakeWindows {
    fn new(available: bool, refuse: bool) -> Arc<Self> {
        Arc::new(Self {
            available,
            refuse: AtomicBool::new(refuse),
            enabled: AtomicBool::new(false),
        })
    }

    fn enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }
}

impl Autostart for FakeWindows {
    fn is_available(&self) -> bool {
        self.available
    }

    fn is_enabled(&self) -> Result<bool, AutostartError> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(AutostartError);
        }
        Ok(self.enabled())
    }

    fn set_enabled(&self, enabled: bool) -> Result<(), AutostartError> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(AutostartError);
        }
        self.enabled.store(enabled, Ordering::SeqCst);
        Ok(())
    }
}

#[tokio::test]
async fn should_enable_autostart_when_launched_for_the_first_time() {
    // Arrange
    let harness = harness();
    let windows = FakeWindows::new(true, false);

    // Act
    harness
        .core
        .apply_default_autostart(windows.clone())
        .await
        .expect("défaut appliqué");

    // Assert
    assert!(windows.enabled());
}

#[tokio::test]
async fn should_keep_autostart_disabled_when_user_disabled_it_in_windows() {
    // Arrange
    let harness = harness();
    let windows = FakeWindows::new(true, false);
    harness
        .core
        .apply_default_autostart(windows.clone())
        .await
        .expect("défaut appliqué");
    windows.enabled.store(false, Ordering::SeqCst);

    // Act
    harness
        .core
        .apply_default_autostart(windows.clone())
        .await
        .expect("second lancement");

    // Assert
    assert!(!windows.enabled());
}

#[tokio::test]
async fn should_keep_explicit_choice_when_default_not_applied_yet() {
    // Arrange
    let harness = harness();
    let windows = FakeWindows::new(true, false);
    harness
        .core
        .set_autostart(windows.clone(), false)
        .await
        .expect("choix enregistré");

    // Act
    harness
        .core
        .apply_default_autostart(windows.clone())
        .await
        .expect("lancement suivant");

    // Assert
    assert!(!windows.enabled());
}

#[tokio::test]
async fn should_leave_windows_untouched_when_not_installed() {
    // Arrange
    let harness = harness();
    let windows = FakeWindows::new(false, false);

    // Act
    harness
        .core
        .apply_default_autostart(windows.clone())
        .await
        .expect("rien à faire");

    // Assert
    assert!(!windows.enabled());
}

#[tokio::test]
async fn should_apply_default_after_install_when_development_ran_first() {
    // Arrange
    let harness = harness();
    harness
        .core
        .apply_default_autostart(FakeWindows::new(false, false))
        .await
        .expect("lancement en développement");
    let installed = FakeWindows::new(true, false);

    // Act
    harness
        .core
        .apply_default_autostart(installed.clone())
        .await
        .expect("premier lancement installé");

    // Assert
    assert!(installed.enabled());
}

#[tokio::test]
async fn should_return_new_state_when_autostart_changed() {
    // Arrange
    let harness = harness();
    let windows = FakeWindows::new(true, false);

    // Act
    let status = harness.core.set_autostart(windows, true).await;

    // Assert
    assert_eq!(
        status.expect("changé"),
        AutostartStatus {
            available: true,
            enabled: true
        }
    );
}

#[tokio::test]
async fn should_report_unavailable_when_not_installed() {
    // Arrange
    let harness = harness();
    let windows = FakeWindows::new(false, false);

    // Act
    let status = harness.core.autostart_status(windows).await;

    // Assert
    assert_eq!(
        status.expect("état lu"),
        AutostartStatus {
            available: false,
            enabled: false
        }
    );
}

#[tokio::test]
async fn should_refuse_change_when_not_installed() {
    // Arrange
    let harness = harness();
    let windows = FakeWindows::new(false, false);

    // Act
    let status = harness.core.set_autostart(windows, true).await;

    // Assert
    assert!(matches!(status, Err(SessionError::Autostart(_))));
}

#[tokio::test]
async fn should_fail_when_windows_refuses_the_change() {
    // Arrange
    let harness = harness();
    let windows = FakeWindows::new(true, true);

    // Act
    let status = harness.core.set_autostart(windows, true).await;

    // Assert
    assert!(matches!(status, Err(SessionError::Autostart(_))));
}

#[tokio::test]
async fn should_not_retry_default_when_windows_refused_it_once() {
    // Arrange
    let harness = harness();
    let windows = FakeWindows::new(true, true);
    let refused = harness.core.apply_default_autostart(windows.clone()).await;
    assert!(refused.is_err(), "refus attendu");
    windows.refuse.store(false, Ordering::SeqCst);

    // Act
    harness
        .core
        .apply_default_autostart(windows.clone())
        .await
        .expect("lancement suivant");

    // Assert
    assert!(!windows.enabled());
}

#[tokio::test]
async fn should_fail_when_windows_refuses_the_reading() {
    // Arrange
    let harness = harness();
    let windows = FakeWindows::new(true, true);

    // Act
    let status = harness.core.autostart_status(windows).await;

    // Assert
    assert!(matches!(status, Err(SessionError::Autostart(_))));
}
