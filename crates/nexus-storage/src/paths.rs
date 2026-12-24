//! Emplacement des bases dans le dossier de données (ADR-0013).
//!
//! Les bases des profils vivent dans un sous-dossier : aucun identifiant de profil, même
//! `profiles`, ne peut désigner le fichier du registre.

use std::path::{Path, PathBuf};

use nexus_core::ProfileId;

const REGISTRY_FILE: &str = "profiles.sqlite";
const PROFILES_FOLDER: &str = "profiles";

/// Chemin du registre des profils.
pub(crate) fn registry_path(data_dir: &Path) -> PathBuf {
    data_dir.join(REGISTRY_FILE)
}

/// Dossier des bases des profils.
pub(crate) fn profiles_folder(data_dir: &Path) -> PathBuf {
    data_dir.join(PROFILES_FOLDER)
}

/// Chemin de la base d'un profil.
pub(crate) fn profile_path(data_dir: &Path, id: &ProfileId) -> PathBuf {
    profiles_folder(data_dir).join(format!("{id}.sqlite"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_place_registry_at_data_dir_root() {
        // Arrange
        let data_dir = Path::new("donnees");

        // Act
        let path = registry_path(data_dir);

        // Assert
        assert_eq!(path, Path::new("donnees").join("profiles.sqlite"));
    }

    #[test]
    fn should_place_profile_database_in_profiles_folder() {
        // Arrange
        let id: ProfileId = "melvyn".parse().expect("identifiant valide");

        // Act
        let path = profile_path(Path::new("donnees"), &id);

        // Assert
        assert_eq!(
            path,
            Path::new("donnees").join("profiles").join("melvyn.sqlite")
        );
    }

    #[test]
    fn should_not_collide_when_profile_id_is_profiles() {
        // Arrange
        let id: ProfileId = "profiles".parse().expect("identifiant valide");
        let data_dir = Path::new("donnees");

        // Act
        let path = profile_path(data_dir, &id);

        // Assert
        assert_ne!(path, registry_path(data_dir));
    }
}
