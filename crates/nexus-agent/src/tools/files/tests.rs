//! Faux dossiers de l'agent, et tests de la désignation des chemins.

use super::*;
use crate::files::{FileEntry, FolderContent, FoundFiles, FoundPlace};
use tokio_util::sync::CancellationToken;

/// Dossiers dont chaque fichier contient `text`, et dont chaque liste rend `entries`.
pub(crate) struct FakeFiles {
    pub(crate) text: Result<String, FileError>,
    pub(crate) entries: Vec<FileEntry>,
    pub(crate) is_complete: bool,
    /// Nombre de fichiers trouvés par dossier.
    pub(crate) found: usize,
    /// Ce qui arrive pendant une lecture.
    pub(crate) during_read: Option<Box<dyn Fn() + Send + Sync>>,
}

impl FakeFiles {
    pub(crate) fn reading(text: &str) -> Self {
        Self {
            text: Ok(text.to_owned()),
            entries: Vec::new(),
            is_complete: true,
            found: 1,
            during_read: None,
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

    fn read(&self, _place: &FilePlace) -> Result<String, FileError> {
        if let Some(during) = &self.during_read {
            during();
        }
        self.text.clone()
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
fn should_name_folder_by_its_last_part_when_unique() {
    // Arrange
    let folders = vec![folder(1, r"C:\Users\a\Documents"), folder(2, r"D:\Photos")];

    // Act
    let labels = labels(folders);

    // Assert
    assert_eq!(labels, ["Documents", "Photos"]);
}

#[test]
fn should_add_identifier_when_two_folders_share_a_name() {
    // Arrange
    let folders = vec![
        folder(3, r"C:\Users\a\Documents"),
        folder(7, r"D:\documents"),
    ];

    // Act
    let labels = labels(folders);

    // Assert
    assert_eq!(labels, ["Documents (3)", "documents (7)"]);
}

#[test]
fn should_give_folder_and_names_when_path_uses_either_separator() {
    // Arrange
    let roots = labelled(vec![folder(1, r"C:\Users\a\Documents")]);

    // Act
    let place = place(roots, r"documents/Factures\edf.txt");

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
