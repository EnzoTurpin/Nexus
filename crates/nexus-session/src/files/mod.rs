//! Fichiers des dossiers autorisés (ADR-0018, D3 et D4). Chaque chemin est résolu de nouveau par
//! le système à chaque appel : il doit rester dans son dossier et passer lui-même le filtre des
//! dossiers refusés.

use std::fs::{File, Metadata};
use std::io::{ErrorKind, Read as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::Timestamp;
use nexus_agent::{
    CancellationToken, CheckedChange, FileChange, FileEntry, FileError, FileLibrary, FilePlace,
    FolderContent, FoundFiles, folded,
};
use nexus_storage::AllowedFolder;

use crate::folder_filter::{accepted, has_plain_name};
use crate::folders::{FolderSystem, is_unchanged};

mod change;
mod disk;
mod edit;
mod names;
mod readable;
mod text;
mod walk;

pub use disk::{DiskSystem, DocumentReader, OpenedPath};
use readable::Format;
use walk::Limits;

/// Taille maximale d'un fichier texte, en octets.
const MAX_FILE_BYTES: u64 = 5 * 1024 * 1024;
/// Celle d'un PDF ou d'un document Word : ses images comptent, même si elles ne sont pas lues.
const MAX_DOCUMENT_BYTES: u64 = 20 * 1024 * 1024;

/// Codes de Windows quand un autre programme utilise le fichier.
const SHARING_VIOLATION: i32 = 32;
const LOCK_VIOLATION: i32 = 33;

/// Fichiers donnés à l'agent, dans les limites des dossiers autorisés.
#[must_use]
pub fn file_library(
    folders: Arc<dyn FolderSystem>,
    disk: Arc<dyn DiskSystem>,
    documents: Arc<dyn DocumentReader>,
) -> Arc<dyn FileLibrary> {
    Arc::new(GuardedFiles {
        folders,
        disk,
        documents,
    })
}

struct GuardedFiles {
    folders: Arc<dyn FolderSystem>,
    disk: Arc<dyn DiskSystem>,
    documents: Arc<dyn DocumentReader>,
}

/// Chemin vérifié : l'original résolu, pour ouvrir, et sa forme ordinaire, pour comparer.
struct Checked {
    resolved: PathBuf,
    ordinary: String,
}

impl GuardedFiles {
    /// Chemin réel de `place`, s'il est toujours permis.
    fn check_place(&self, place: &FilePlace, protected: &[PathBuf]) -> Result<Checked, FileError> {
        let folder = &place.folder.path;
        let is_plain = place.inside.iter().all(|name| has_plain_name(name));
        if !is_plain || !is_unchanged(self.folders.as_ref(), protected, folder) {
            return Err(FileError::NotFound);
        }
        let mut target = self
            .folders
            .resolve(Path::new(folder))
            .map_err(|_already_logged| FileError::NotFound)?;
        for name in &place.inside {
            target.push(name);
            let metadata =
                std::fs::symlink_metadata(&target).map_err(|error| disk_error(&error))?;
            // Ce qui n'est pas listé ne se lit pas non plus, même en connaissant son nom.
            if walk::is_hidden(&metadata) {
                return Err(FileError::NotFound);
            }
        }
        let resolved = std::fs::canonicalize(&target).map_err(|error| disk_error(&error))?;
        let ordinary = accepted(&resolved, protected).ok_or(FileError::NotFound)?;
        // Le disque doit rendre le chemin demandé, à la casse près : une jonction ou un nom court
        // mène ailleurs, même à l'intérieur du dossier.
        let asked = std::iter::once(folder)
            .chain(&place.inside)
            .map(|name| name.to_lowercase())
            .collect::<Vec<_>>()
            .join("\\");
        if ordinary.to_lowercase() != asked {
            return Err(FileError::NotFound);
        }
        Ok(Checked { resolved, ordinary })
    }

    /// Octets du fichier vérifié `checked`, s'il y en a `limit` au plus.
    fn bytes(&self, checked: &Checked, limit: u64) -> Result<Vec<u8>, FileError> {
        let metadata = std::fs::metadata(&checked.resolved).map_err(|error| disk_error(&error))?;
        // Windows refuse d'ouvrir un dossier : sans ce contrôle, ce serait une erreur système.
        if !metadata.is_file() {
            return Err(FileError::NotText);
        }
        // Refusé avant l'ouverture : lire un fichier gardé en ligne le téléchargerait.
        if metadata.len() > limit {
            return Err(FileError::TooLarge);
        }
        let file = File::open(&checked.resolved).map_err(|error| disk_error(&error))?;
        self.content(&file, &checked.resolved, limit)
    }

    /// Octets de `file`, si c'est bien `path` qui est ouvert et s'il y en a `limit` au plus.
    fn content(&self, file: &File, path: &Path, limit: u64) -> Result<Vec<u8>, FileError> {
        if self.ensure_opened(file, path)? > 1 {
            return Err(FileError::Linked);
        }
        let mut bytes = Vec::new();
        // La taille annoncée peut changer pendant la lecture : c'est la lecture qui est bornée.
        file.take(limit + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| disk_error(&error))?;
        if bytes.len() as u64 > limit {
            return Err(FileError::TooLarge);
        }
        Ok(bytes)
    }

    /// Vérifie que `file` est l'élément `path` : un dossier du chemin a pu être remplacé par une
    /// jonction entre la vérification et l'ouverture. Rend son nombre de liens physiques.
    fn ensure_opened(&self, file: &File, path: &Path) -> Result<u32, FileError> {
        let opened = self.disk.opened(file).map_err(|error| disk_error(&error))?;
        if opened.path == path {
            Ok(opened.links)
        } else {
            Err(FileError::NotFound)
        }
    }
}

impl FileLibrary for GuardedFiles {
    fn list(
        &self,
        place: &FilePlace,
        cancel: &CancellationToken,
    ) -> Result<FolderContent, FileError> {
        let protected = self.folders.protected();
        let checked = self.check_place(place, &protected)?;
        let children = walk::children(&checked.resolved, &mut Limits::new(&protected, cancel))
            .map_err(|error| disk_error(&error))?;
        let mut entries: Vec<FileEntry> = children.items.iter().map(entry).collect();
        entries.sort_by_cached_key(|entry| (!entry.is_folder, folded(&entry.name)));
        Ok(FolderContent {
            entries,
            is_complete: children.is_complete,
        })
    }

    fn search(
        &self,
        folders: &[AllowedFolder],
        words: &[String],
        cancel: &CancellationToken,
    ) -> FoundFiles {
        let protected = self.folders.protected();
        let mut walk = walk::Walk::new(words, Limits::new(&protected, cancel));
        for folder in folders {
            let root = FilePlace {
                folder: folder.clone(),
                inside: Vec::new(),
            };
            match self.check_place(&root, &protected) {
                Ok(checked) => walk.visit(root, checked.resolved),
                // Clé débranchée ou dossier remplacé : la recherche le signale comme partielle.
                Err(_) => walk.skip(),
            }
        }
        walk.finish()
    }

    fn read(&self, place: &FilePlace, cancel: &CancellationToken) -> Result<String, FileError> {
        let checked = self.check_place(place, &self.folders.protected())?;
        let format = readable::format(&checked.ordinary)?;
        let bytes = self.bytes(&checked, max_bytes(format))?;
        match format {
            Format::Text => text::decoded(&bytes).ok_or(FileError::NotText),
            Format::Document(kind) => {
                let text = self.documents.text(kind, bytes, cancel)?;
                Ok(text::cleaned(&text))
            }
        }
    }

    fn check(&self, change: &FileChange) -> Result<CheckedChange, FileError> {
        self.check_change(change)
    }

    fn apply(
        &self,
        change: &FileChange,
        shown: &CheckedChange,
        cancel: &CancellationToken,
    ) -> Result<(), FileError> {
        self.apply_change(change, shown, cancel)
    }
}

const fn max_bytes(format: Format) -> u64 {
    match format {
        Format::Text => MAX_FILE_BYTES,
        Format::Document(_) => MAX_DOCUMENT_BYTES,
    }
}

fn entry(child: &walk::Child) -> FileEntry {
    let is_folder = child.metadata.is_dir();
    FileEntry {
        name: child.name.clone(),
        is_folder,
        size: if is_folder { 0 } else { child.metadata.len() },
        modified: modified_at(&child.metadata),
        is_readable: !is_folder
            && readable::format(&child.ordinary)
                .is_ok_and(|format| child.metadata.len() <= max_bytes(format)),
    }
}

/// Date de modification ; rien si le disque ne la donne pas ou si elle est hors du calendrier.
fn modified_at(metadata: &Metadata) -> Option<Timestamp> {
    match metadata.modified().map(Timestamp::try_from) {
        Ok(Ok(instant)) => Some(instant),
        Ok(Err(_)) | Err(_) => None,
    }
}

/// Le chemin est personnel : seule la nature de l'erreur est journalisée.
fn disk_error(error: &std::io::Error) -> FileError {
    match error.kind() {
        ErrorKind::NotFound | ErrorKind::NotADirectory | ErrorKind::InvalidFilename => {
            FileError::NotFound
        }
        ErrorKind::AlreadyExists => FileError::Exists,
        ErrorKind::CrossesDevices => FileError::OtherDisk,
        kind => {
            tracing::warn!(
                ?kind,
                code = error.raw_os_error(),
                "opération refusée par le disque"
            );
            match error.raw_os_error() {
                Some(SHARING_VIOLATION | LOCK_VIOLATION) => FileError::Busy,
                _ if kind == ErrorKind::PermissionDenied => FileError::Denied,
                _ => FileError::Unavailable,
            }
        }
    }
}

#[cfg(test)]
mod bench;
#[cfg(test)]
mod change_tests;
#[cfg(test)]
mod tests;
