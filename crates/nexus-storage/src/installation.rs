//! Installations de NEXUS qui partagent un dossier de sauvegardes (ADR-0024, D5).

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::backup::BACKUP_FOLDER_NAME;
use crate::error::StorageError;

/// Nom d'une installation de NEXUS dans le dossier choisi : seize chiffres hexadécimaux.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installation(String);

impl Installation {
    /// Lit un nom ; rien s'il ne peut pas en être un, comme un chemin.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        let is_hexadecimal = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
        (name.len() == 16 && name.bytes().all(is_hexadecimal)).then(|| Self(name.to_owned()))
    }

    /// Nom du dossier de cette installation.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Installations qui ont des sauvegardes dans le dossier `chosen`.
///
/// # Errors
///
/// [`StorageError::Io`] si le dossier existe mais ne se lit pas.
pub fn installations_in(chosen: &Path) -> Result<Vec<Installation>, StorageError> {
    let names = folder_names(&chosen.join(BACKUP_FOLDER_NAME))?;
    Ok(names
        .iter()
        .filter_map(|name| Installation::parse(name))
        .collect())
}

/// Noms des dossiers de `path` ; aucun s'il n'existe pas. Un lien n'est pas un dossier.
pub(crate) fn folder_names(path: &Path) -> Result<Vec<String>, StorageError> {
    let entries = match fs::read_dir(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            names.extend(entry.file_name().to_str().map(str::to_owned));
        }
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_refuse_installation_name_when_it_is_a_path() {
        // Act
        let parsed = Installation::parse(r"..\..\..\aaaaaaa");

        // Assert
        assert_eq!(parsed, None);
    }
}
