//! Opérations de Windows sur les fichiers (ADR-0018), appelées seulement depuis Rust.

use std::fs::File;
use std::io;
use std::path::Path;

use nexus_session::{CancellationToken, DiskSystem, FileError, OpenedPath};
use nexus_windows::RecycleError;

/// Disques du PC.
pub struct WindowsDisk;

impl DiskSystem for WindowsDisk {
    fn opened(&self, file: &File) -> io::Result<OpenedPath> {
        let opened = nexus_windows::opened_file(file)?;
        Ok(OpenedPath {
            path: opened.path,
            links: opened.links,
        })
    }

    fn hold_folder(&self, path: &Path) -> io::Result<File> {
        nexus_windows::hold_folder(path)
    }

    fn open_alone(&self, path: &Path) -> io::Result<File> {
        nexus_windows::open_alone(path)
    }

    fn move_without_replacing(&self, from: &Path, to: &Path) -> io::Result<()> {
        nexus_windows::move_without_replacing(from, to)
    }

    fn recycle(&self, path: &str, cancel: &CancellationToken) -> Result<(), FileError> {
        let cancel = cancel.clone();
        nexus_windows::recycle(path, move || cancel.is_cancelled()).map_err(|error| {
            tracing::warn!(%error, "élément non mis à la corbeille");
            match error {
                RecycleError::NoRecycleBin => FileError::NoRecycleBin,
                RecycleError::Deleted => FileError::Deleted,
                RecycleError::Cancelled => FileError::Cancelled,
                // Le plus souvent, un programme tient le fichier ouvert.
                RecycleError::Windows(_) => FileError::Denied,
                RecycleError::Interrupted => FileError::Unavailable,
            }
        })
    }
}
