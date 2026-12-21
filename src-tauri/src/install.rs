//! Dit si NEXUS tourne installé, ou depuis un dossier de compilation.

use std::path::Path;

/// Désinstalleur que l'installateur NSIS de Tauri pose à côté de l'application.
const UNINSTALLER: &str = "uninstall.exe";

/// Vrai pour l'application installée : Windows ne connaît son identifiant que par le raccourci
/// créé à l'installation, et seul ce chemin est assez stable pour être lancé au démarrage.
pub fn is_installed() -> bool {
    match tauri::utils::platform::current_exe() {
        Ok(exe) => has_uninstaller(&exe),
        Err(error) => {
            tracing::warn!(%error, "chemin de l'application inconnu");
            false
        }
    }
}

fn has_uninstaller(exe: &Path) -> bool {
    exe.with_file_name(UNINSTALLER).is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_count_as_installed_when_uninstaller_is_beside() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        std::fs::write(dir.path().join(UNINSTALLER), []).expect("désinstalleur posé");

        // Act
        let installed = has_uninstaller(&dir.path().join("nexus.exe"));

        // Assert
        assert!(installed);
    }

    #[test]
    fn should_not_count_as_installed_when_run_from_any_build_directory() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");

        // Act
        let installed = has_uninstaller(&dir.path().join("nexus.exe"));

        // Assert
        assert!(!installed);
    }
}
