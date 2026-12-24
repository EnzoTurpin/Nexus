//! Tests des sauvegardes, sur de vrais dossiers temporaires et une fausse fenêtre de choix.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tempfile::TempDir;

use crate::error::SessionError;
use crate::folders::{FolderSystem, FolderSystemError};
use crate::test_support::{harness, unlocked_harness};

/// Utilisateur qui choisit `choice`, sur un disque où `protected` est interdit.
struct Chooser {
    choice: Option<PathBuf>,
    protected: Vec<PathBuf>,
}

impl FolderSystem for Chooser {
    fn pick(&self) -> Result<Option<PathBuf>, FolderSystemError> {
        Ok(self.choice.clone())
    }

    fn resolve(&self, path: &Path) -> Result<PathBuf, FolderSystemError> {
        Ok(path.to_owned())
    }

    fn protected(&self) -> Vec<PathBuf> {
        self.protected.clone()
    }
}

fn choosing(path: &Path) -> Arc<Chooser> {
    Arc::new(Chooser {
        choice: Some(path.to_owned()),
        protected: Vec::new(),
    })
}

fn usb_key() -> TempDir {
    tempfile::tempdir().expect("clé USB")
}

#[tokio::test]
async fn should_save_today_when_nothing_was_saved() {
    // Arrange
    let harness = harness();

    // Act
    harness.core.back_up().await.expect("sauvegardé");

    // Assert
    let status = harness.core.backup_status().await.expect("état lu");
    assert_eq!(status.last_local.as_deref(), Some("2026-12-20"));
    assert_eq!(status.folder, None);
}

#[tokio::test]
async fn should_copy_at_once_when_folder_is_chosen() {
    // Arrange
    let harness = harness();
    let key = usb_key();

    // Act
    let status = harness
        .core
        .choose_backup_folder(choosing(key.path()))
        .await;

    // Assert
    let status = status.expect("choix accepté").expect("dossier choisi");
    assert!(status.folder_available);
    assert_eq!(status.last_in_folder.as_deref(), Some("2026-12-20"));
}

#[tokio::test]
async fn should_say_unavailable_when_disk_is_unplugged() {
    // Arrange
    let harness = harness();
    let key = usb_key();
    harness
        .core
        .choose_backup_folder(choosing(key.path()))
        .await
        .expect("choix accepté");
    key.close().expect("clé retirée");

    // Act
    let saved = harness.core.back_up().await;

    // Assert
    assert!(saved.is_ok());
    let status = harness.core.backup_status().await.expect("état lu");
    assert!(!status.folder_available);
    assert_eq!(status.last_in_folder, None);
}

#[tokio::test]
async fn should_keep_copies_when_folder_is_forgotten() {
    // Arrange
    let harness = harness();
    let key = usb_key();
    harness
        .core
        .choose_backup_folder(choosing(key.path()))
        .await
        .expect("choix accepté");

    // Act
    let status = harness.core.forget_backup_folder().await.expect("oublié");

    // Assert
    assert_eq!(status.folder, None);
    assert!(key.path().join("Sauvegardes NEXUS/2026-12-20").is_dir());
}

#[tokio::test]
async fn should_refuse_folder_when_it_is_protected() {
    // Arrange
    let harness = harness();
    let key = usb_key();
    let chooser = Arc::new(Chooser {
        choice: Some(key.path().join("données")),
        protected: vec![key.path().to_owned()],
    });

    // Act
    let chosen = harness.core.choose_backup_folder(chooser).await;

    // Assert
    assert!(matches!(chosen, Err(SessionError::BackupFolderRefused)));
}

#[tokio::test]
async fn should_refuse_folder_when_it_is_on_the_network() {
    // Arrange
    let harness = harness();

    // Act
    let chosen = harness
        .core
        .choose_backup_folder(choosing(Path::new(r"\\serveur\partage")))
        .await;

    // Assert
    assert!(matches!(chosen, Err(SessionError::BackupFolderRefused)));
}

#[tokio::test]
async fn should_refuse_folder_choice_when_profile_open() {
    // Arrange
    let harness = unlocked_harness().await;
    let key = usb_key();

    // Act
    let chosen = harness
        .core
        .choose_backup_folder(choosing(key.path()))
        .await;

    // Assert
    assert!(matches!(chosen, Err(SessionError::ProfileOpen)));
}

#[tokio::test]
async fn should_change_nothing_when_choice_is_closed() {
    // Arrange
    let harness = harness();
    let chooser = Arc::new(Chooser {
        choice: None,
        protected: Vec::new(),
    });

    // Act
    let chosen = harness.core.choose_backup_folder(chooser).await;

    // Assert
    assert!(chosen.is_ok_and(|status| status.is_none()));
}
