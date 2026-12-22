//! Faux dossiers de l'agent, et tests de la désignation des chemins.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::files::{
    CheckedChange, FileChange, FileEntry, FileError, FolderContent, FoundFiles, FoundPlace,
};
use tokio_util::sync::CancellationToken;

type DuringRead = Box<dyn Fn(&CancellationToken) + Send + Sync>;

/// Dossiers dont chaque fichier contient `text`, et dont chaque liste rend `entries`.
pub(crate) struct FakeFiles {
    pub(crate) text: Result<String, FileError>,
    pub(crate) entries: Vec<FileEntry>,
    pub(crate) is_complete: bool,
    /// Nombre de fichiers trouvés par dossier.
    pub(crate) found: usize,
    /// Ce qui arrive pendant une lecture, avec ce qui peut l'annuler.
    pub(crate) during_read: Option<DuringRead>,
    /// Ce qui arrive pendant un changement.
    pub(crate) during_apply: Option<Box<dyn Fn() + Send + Sync>>,
    /// Chemins réels rendus par les prochaines vérifications, le dernier d'abord.
    pub(crate) paths: Mutex<Vec<String>>,
    /// Issue de chaque changement.
    pub(crate) change: Result<(), FileError>,
    /// Nombre de changements exécutés.
    pub(crate) applied: Arc<AtomicUsize>,
}

impl FakeFiles {
    pub(crate) fn reading(text: &str) -> Self {
        Self {
            text: Ok(text.to_owned()),
            entries: Vec::new(),
            is_complete: true,
            found: 1,
            during_read: None,
            during_apply: None,
            paths: Mutex::new(Vec::new()),
            change: Ok(()),
            applied: Arc::default(),
        }
    }
}

impl FileLibrary for FakeFiles {
    fn list(
        &self,
        _place: &FilePlace,
        _cancel: &CancellationToken,
    ) -> Result<FolderContent, FileError> {
        Ok(FolderContent {
            entries: self.entries.clone(),
            is_complete: self.is_complete,
        })
    }

    fn search(
        &self,
        folders: &[AllowedFolder],
        words: &[String],
        _cancel: &CancellationToken,
    ) -> FoundFiles {
        let each = |folder: &AllowedFolder| FoundPlace {
            place: FilePlace {
                folder: folder.clone(),
                inside: vec!["2026".to_owned(), format!("{}.txt", words.join(" "))],
            },
            is_folder: false,
        };
        let places = folders
            .iter()
            .flat_map(|folder| std::iter::repeat_n(each(folder), self.found));
        FoundFiles {
            places: places.collect(),
            is_complete: self.is_complete,
        }
    }

    fn read(&self, _place: &FilePlace, cancel: &CancellationToken) -> Result<String, FileError> {
        if let Some(during) = &self.during_read {
            during(cancel);
        }
        self.text.clone()
    }

    fn check(&self, _change: &FileChange) -> Result<CheckedChange, FileError> {
        let next = self.paths.lock().expect("verrou libre").pop();
        let path = next.unwrap_or_else(|| r"C:\Users\melvyn\Documents\courses.txt".to_owned());
        Ok(CheckedChange {
            path,
            destination: None,
            is_folder: false,
            stamp: None,
            before: None,
        })
    }

    fn apply(
        &self,
        _change: &FileChange,
        _shown: &CheckedChange,
        _cancel: &CancellationToken,
    ) -> Result<(), FileError> {
        self.applied.fetch_add(1, Ordering::Relaxed);
        if let Some(during) = &self.during_apply {
            during();
        }
        self.change
    }
}

fn folder(id: i64, path: &str) -> AllowedFolder {
    AllowedFolder {
        id,
        path: path.to_owned(),
    }
}

fn labels(folders: Vec<AllowedFolder>) -> Vec<String> {
    labelled(folders)
        .into_iter()
        .map(|root| root.label)
        .collect()
}

#[test]
fn should_name_folder_by_its_last_part_and_identifier_when_listed() {
    // Arrange
    let folders = vec![folder(1, r"C:\Users\a\Documents"), folder(2, r"D:\Photos")];

    // Act
    let labels = labels(folders);

    // Assert
    assert_eq!(labels, ["Documents#1", "Photos#2"]);
}

#[test]
fn should_give_distinct_names_when_two_folders_share_a_name() {
    // Arrange
    let folders = vec![
        folder(3, r"C:\Users\a\Documents"),
        folder(7, r"D:\documents"),
    ];

    // Act
    let labels = labels(folders);

    // Assert
    assert_eq!(labels, ["Documents#3", "documents#7"]);
}

#[test]
fn should_give_folder_and_names_when_path_uses_either_separator() {
    // Arrange
    let roots = labelled(vec![folder(1, r"C:\Users\a\Documents")]);

    // Act
    let place = place(roots, r"documents#1/Factures\edf.txt");

    // Assert
    let place = place.expect("endroit trouvé");
    assert_eq!(place.folder.id, 1);
    assert_eq!(place.inside, ["Factures", "edf.txt"]);
}

#[test]
fn should_find_nothing_when_path_starts_outside_allowed_folders() {
    // Arrange
    let roots = labelled(vec![folder(1, r"C:\Users\a\Documents")]);

    // Act
    let place = place(roots, r"C:\Users\a\Documents\edf.txt");

    // Assert
    assert!(matches!(place, Err(ToolError::NotFound)));
}
