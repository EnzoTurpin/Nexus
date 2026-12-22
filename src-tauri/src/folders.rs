//! Dossiers de Windows (ADR-0018) : fenêtre de choix et chemins réels, lus seulement depuis Rust.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use nexus_session::{FolderSystem, FolderSystemError};
use tauri::{AppHandle, Manager as _, Runtime};
use tauri_plugin_dialog::DialogExt as _;

use crate::labels;
use crate::window::MAIN_WINDOW;

/// Dossiers partagés avec les commandes.
pub type SharedFolders = Arc<dyn FolderSystem>;

/// Variables où Windows donne ses propres dossiers et ceux des applications.
const PROTECTED_VARIABLES: [&str; 6] = [
    "SystemRoot",
    "ProgramFiles",
    "ProgramFiles(x86)",
    "ProgramData",
    "APPDATA",
    "LOCALAPPDATA",
];

/// Dossiers du PC ; la fenêtre de choix s'ouvre devant celle de NEXUS.
pub struct WindowsFolders<R: Runtime>(pub AppHandle<R>);

impl<R: Runtime> WindowsFolders<R> {
    /// Données, journaux et programme de NEXUS, où qu'ils soient.
    fn own_folders(&self) -> Vec<PathBuf> {
        let paths = self.0.path();
        let program = std::env::current_exe().map(|program| program.parent().map(Path::to_owned));
        let mut folders: Vec<PathBuf> = Vec::new();
        for folder in [paths.app_data_dir(), paths.app_log_dir()] {
            match folder {
                Ok(folder) => folders.push(folder),
                Err(error) => tracing::warn!(%error, "dossier de NEXUS introuvable"),
            }
        }
        match program {
            Ok(folder) => folders.extend(folder),
            Err(error) => tracing::warn!(kind = ?error.kind(), "programme de NEXUS introuvable"),
        }
        folders
    }
}

impl<R: Runtime> FolderSystem for WindowsFolders<R> {
    fn pick(&self) -> Result<Option<PathBuf>, FolderSystemError> {
        let mut dialog = self.0.dialog().file().set_title(labels::PICK_FOLDER_TITLE);
        if let Some(window) = self.0.get_webview_window(MAIN_WINDOW) {
            dialog = dialog.set_parent(&window);
        }
        let Some(picked) = dialog.blocking_pick_folder() else {
            return Ok(None);
        };
        picked.into_path().map(Some).map_err(|_not_a_path| {
            tracing::warn!("le choix n'est pas un dossier du PC");
            FolderSystemError
        })
    }

    fn resolve(&self, path: &Path) -> Result<PathBuf, FolderSystemError> {
        resolve(path)
    }

    fn protected(&self) -> Vec<PathBuf> {
        let mut folders = self.own_folders();
        folders.extend(
            PROTECTED_VARIABLES
                .iter()
                .filter_map(std::env::var_os)
                .map(PathBuf::from),
        );
        folders
            .into_iter()
            // Illisible, le dossier reste protégé sous le chemin donné par Windows.
            .map(|path| resolve(&path).unwrap_or(path))
            .collect()
    }
}

fn resolve(path: &Path) -> Result<PathBuf, FolderSystemError> {
    let resolved = std::fs::canonicalize(path).map_err(|error| unreadable(&error))?;
    let metadata = std::fs::metadata(&resolved).map_err(|error| unreadable(&error))?;
    if metadata.is_dir() {
        Ok(resolved)
    } else {
        tracing::warn!("ce n'est pas un dossier");
        Err(FolderSystemError)
    }
}

/// Le chemin est personnel : seule la nature de l'erreur est journalisée.
fn unreadable(error: &std::io::Error) -> FolderSystemError {
    tracing::warn!(kind = ?error.kind(), "dossier illisible");
    FolderSystemError
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_give_real_path_when_folder_exists() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        std::fs::create_dir(dir.path().join("Photos")).expect("dossier créé");

        // Act
        let resolved = resolve(&dir.path().join("photos").join("..").join("PHOTOS"));

        // Assert
        assert!(resolved.is_ok_and(|path| path.ends_with("Photos")));
    }

    #[test]
    fn should_refuse_path_when_it_is_a_file() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        let file = dir.path().join("note.txt");
        std::fs::write(&file, "texte").expect("fichier écrit");

        // Act
        let resolved = resolve(&file);

        // Assert
        assert_eq!(resolved, Err(FolderSystemError));
    }
}
