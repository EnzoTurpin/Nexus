//! Tests des dossiers autorisés, sur un faux disque et une fausse fenêtre de choix.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use jiff::{SignedDuration, Timestamp};
use nexus_agent::SecretString;
use nexus_core::Clock;

use crate::error::SessionError;
use crate::folders::{FolderSystem, FolderSystemError};
use crate::ipc::AllowedFolderDto;
use crate::test_support::{Harness, harness, now, pin, unlocked_harness, unlocked_harness_at};

/// Disque où chaque chemin est réel, sauf ceux de `moved`, et où l'utilisateur choisit `choice`.
#[derive(Default)]
struct FakeDisk {
    choice: Option<&'static str>,
    moved: Option<(&'static str, &'static str)>,
    missing: Option<&'static str>,
    asked: AtomicUsize,
}

impl FolderSystem for FakeDisk {
    fn pick(&self) -> Result<Option<PathBuf>, FolderSystemError> {
        self.asked.fetch_add(1, Ordering::Relaxed);
        Ok(self.choice.map(PathBuf::from))
    }

    fn resolve(&self, path: &Path) -> Result<PathBuf, FolderSystemError> {
        if self
            .missing
            .is_some_and(|missing| path == Path::new(missing))
        {
            return Err(FolderSystemError);
        }
        let target = self
            .moved
            .filter(|(from, _)| path == Path::new(from))
            .map_or(path, |(_, to)| Path::new(to));
        Ok(target.to_owned())
    }

    fn protected(&self) -> Vec<PathBuf> {
        vec![PathBuf::from(r"D:\NEXUS")]
    }
}

fn choosing(path: &'static str) -> Arc<FakeDisk> {
    Arc::new(FakeDisk {
        choice: Some(path),
        ..FakeDisk::default()
    })
}

async fn add(harness: &Harness, path: &'static str) -> Result<(), SessionError> {
    harness.core.add_folder(choosing(path), pin()).await?;
    Ok(())
}

async fn list(harness: &Harness, disk: FakeDisk) -> Vec<(String, bool)> {
    let folders = harness.core.allowed_folders(Arc::new(disk)).await;
    summary(folders.expect("liste lue"))
}

fn summary(folders: Vec<AllowedFolderDto>) -> Vec<(String, bool)> {
    folders
        .into_iter()
        .map(|folder| (folder.path, folder.available))
        .collect()
}

#[tokio::test]
async fn should_allow_folder_when_user_picks_it() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let added = harness.core.add_folder(choosing(r"D:\Photos"), pin()).await;

    // Assert
    let folders = added.expect("dossier ajouté").expect("dossier choisi");
    assert_eq!(summary(folders), [(r"D:\Photos".to_owned(), true)]);
}

#[tokio::test]
async fn should_change_nothing_when_user_closes_picker() {
    // Arrange
    let harness = unlocked_harness().await;
    let disk = Arc::new(FakeDisk::default());

    // Act
    let added = harness.core.add_folder(disk, pin()).await;

    // Assert
    assert!(added.expect("fenêtre fermée").is_none());
    assert!(list(&harness, FakeDisk::default()).await.is_empty());
}

#[tokio::test]
async fn should_not_open_picker_when_pin_is_wrong() {
    // Arrange
    let harness = unlocked_harness().await;
    let disk = choosing(r"D:\Photos");
    let wrong = Some(SecretString::from("0000"));

    // Act
    let added = harness.core.add_folder(disk.clone(), wrong).await;

    // Assert
    assert!(matches!(added.err(), Some(SessionError::PinRejected)));
    assert_eq!(disk.asked.load(Ordering::Relaxed), 0);
}

#[tokio::test]
async fn should_refuse_folder_when_system_owns_it() {
    // Arrange
    let harness = unlocked_harness().await;

    // Act
    let added = add(&harness, r"C:\Windows\System32").await;

    // Assert
    assert!(matches!(added, Err(SessionError::FolderRefused)));
}

#[tokio::test]
async fn should_refuse_shortcut_when_it_leads_to_protected_folder() {
    // Arrange
    let harness = unlocked_harness().await;
    let disk = Arc::new(FakeDisk {
        choice: Some(r"D:\Photos"),
        moved: Some((r"D:\Photos", r"\\?\D:\NEXUS\profiles")),
        ..FakeDisk::default()
    });

    // Act
    let added = harness.core.add_folder(disk, pin()).await;

    // Assert
    assert!(matches!(added.err(), Some(SessionError::FolderRefused)));
}

#[tokio::test]
async fn should_refuse_folder_when_parent_is_already_allowed() {
    // Arrange
    let harness = unlocked_harness().await;
    add(&harness, r"D:\Photos").await.expect("dossier ajouté");

    // Act
    let added = add(&harness, r"D:\photos\2024").await;

    // Assert
    assert!(matches!(added, Err(SessionError::FolderAlreadyAllowed)));
}

#[tokio::test]
async fn should_replace_subfolder_when_parent_is_added() {
    // Arrange
    let harness = unlocked_harness().await;
    add(&harness, r"D:\Photos\2024")
        .await
        .expect("dossier ajouté");

    // Act
    add(&harness, r"D:\Photos").await.expect("dossier ajouté");

    // Assert
    let folders = list(&harness, FakeDisk::default()).await;
    assert_eq!(folders, [(r"D:\Photos".to_owned(), true)]);
}

#[tokio::test]
async fn should_fail_when_picked_folder_cannot_be_read() {
    // Arrange
    let harness = unlocked_harness().await;
    let disk = Arc::new(FakeDisk {
        choice: Some(r"D:\Photos"),
        missing: Some(r"D:\Photos"),
        ..FakeDisk::default()
    });

    // Act
    let added = harness.core.add_folder(disk, pin()).await;

    // Assert
    assert!(matches!(added.err(), Some(SessionError::FolderSystem(_))));
}

#[tokio::test]
async fn should_refuse_folder_when_twenty_are_allowed() {
    // Arrange
    let harness = unlocked_harness().await;
    for index in 0..20 {
        let path: &'static str = Box::leak(format!(r"D:\Dossier {index}").into_boxed_str());
        add(&harness, path).await.expect("dossier ajouté");
    }

    // Act
    let added = add(&harness, r"D:\Photos").await;

    // Assert
    assert!(matches!(added, Err(SessionError::TooManyFolders)));
}

#[tokio::test]
async fn should_mark_folder_unavailable_when_it_disappeared() {
    // Arrange
    let harness = unlocked_harness().await;
    add(&harness, r"D:\Photos").await.expect("dossier ajouté");
    let disk = FakeDisk {
        missing: Some(r"D:\Photos"),
        ..FakeDisk::default()
    };

    // Act
    let folders = list(&harness, disk).await;

    // Assert
    assert_eq!(folders, [(r"D:\Photos".to_owned(), false)]);
}

#[tokio::test]
async fn should_mark_folder_unavailable_when_replaced_by_shortcut() {
    // Arrange
    let harness = unlocked_harness().await;
    add(&harness, r"D:\Photos").await.expect("dossier ajouté");
    let disk = FakeDisk {
        moved: Some((r"D:\Photos", r"D:\Secrets")),
        ..FakeDisk::default()
    };

    // Act
    let folders = list(&harness, disk).await;

    // Assert
    assert_eq!(folders, [(r"D:\Photos".to_owned(), false)]);
}

#[tokio::test]
async fn should_forget_folder_when_removed() {
    // Arrange
    let harness = unlocked_harness().await;
    let disk = choosing(r"D:\Photos");
    let added = harness.core.add_folder(disk.clone(), pin()).await;
    let id = added.expect("dossier ajouté").expect("dossier choisi")[0].id;

    // Act
    let left = harness.core.remove_folder(disk, pin(), id).await;

    // Assert
    assert!(left.expect("dossier retiré").is_empty());
}

#[tokio::test]
async fn should_keep_folder_when_removal_pin_is_wrong() {
    // Arrange
    let harness = unlocked_harness().await;
    let disk = choosing(r"D:\Photos");
    let added = harness.core.add_folder(disk.clone(), pin()).await;
    let id = added.expect("dossier ajouté").expect("dossier choisi")[0].id;
    let wrong = Some(SecretString::from("0000"));

    // Act
    let refused = harness.core.remove_folder(disk, wrong, id).await;

    // Assert
    assert!(matches!(refused.err(), Some(SessionError::PinRejected)));
    assert_eq!(list(&harness, FakeDisk::default()).await.len(), 1);
}

/// Fenêtre de choix pendant laquelle le profil se verrouille.
struct LockingDisk(Arc<crate::core::AppCore>, tokio::runtime::Handle);

impl FolderSystem for LockingDisk {
    fn pick(&self) -> Result<Option<PathBuf>, FolderSystemError> {
        self.1
            .block_on(self.0.lock_profile())
            .map_err(|_error| FolderSystemError)?;
        Ok(Some(PathBuf::from(r"D:\Photos")))
    }

    fn resolve(&self, path: &Path) -> Result<PathBuf, FolderSystemError> {
        Ok(path.to_owned())
    }

    fn protected(&self) -> Vec<PathBuf> {
        Vec::new()
    }
}

#[tokio::test]
async fn should_allow_nothing_when_profile_locked_during_choice() {
    // Arrange
    let harness = unlocked_harness().await;
    let disk = LockingDisk(Arc::clone(&harness.core), tokio::runtime::Handle::current());

    // Act
    let added = harness.core.add_folder(Arc::new(disk), pin()).await;

    // Assert
    assert!(matches!(added.err(), Some(SessionError::NoActiveProfile)));
}

#[tokio::test]
async fn should_refuse_list_when_no_profile_is_open() {
    // Arrange
    let harness = harness();

    // Act
    let folders = harness.core.allowed_folders(choosing(r"D:\Photos")).await;

    // Assert
    assert!(matches!(folders.err(), Some(SessionError::NoActiveProfile)));
}

/// Horloge partagée avec [`SlowDisk`], qui la fait avancer.
struct SharedClock(Arc<Mutex<Timestamp>>);

impl Clock for SharedClock {
    fn now(&self) -> Timestamp {
        *self.0.lock().expect("verrou libre")
    }
}

/// Fenêtre de choix qui reste ouverte six minutes.
struct SlowDisk(Arc<Mutex<Timestamp>>);

impl FolderSystem for SlowDisk {
    fn pick(&self) -> Result<Option<PathBuf>, FolderSystemError> {
        *self.0.lock().expect("verrou libre") += SignedDuration::from_mins(6);
        Ok(Some(PathBuf::from(r"D:\Photos")))
    }

    fn resolve(&self, path: &Path) -> Result<PathBuf, FolderSystemError> {
        Ok(path.to_owned())
    }

    fn protected(&self) -> Vec<PathBuf> {
        Vec::new()
    }
}

#[tokio::test]
async fn should_allow_nothing_when_choice_takes_too_long() {
    // Arrange
    let time = Arc::new(Mutex::new(now()));
    let harness = unlocked_harness_at(Arc::new(SharedClock(Arc::clone(&time)))).await;

    // Act
    let added = harness
        .core
        .add_folder(Arc::new(SlowDisk(time)), pin())
        .await;

    // Assert
    assert!(matches!(
        added.err(),
        Some(SessionError::FolderChoiceExpired)
    ));
}
