//! Fichiers que l'agent peut lire (ADR-0018). L'agent ne connaît pas le disque : la session lui
//! donne une [`FileLibrary`], qui revérifie chaque chemin.

use std::sync::Arc;

use jiff::Timestamp;
use nexus_storage::AllowedFolder;
use tokio_util::sync::CancellationToken;

use crate::applications::{AppLauncher, NoApplications};

/// Endroit d'un dossier autorisé. Un chemin est personnel : pas de `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct FilePlace {
    pub folder: AllowedFolder,
    /// Noms successifs à partir du dossier ; vide pour le dossier lui-même.
    pub inside: Vec<String>,
}

/// Fichier ou dossier d'une liste.
#[derive(Clone, PartialEq, Eq)]
pub struct FileEntry {
    pub name: String,
    pub is_folder: bool,
    /// Taille en octets ; zéro pour un dossier.
    pub size: u64,
    pub modified: Option<Timestamp>,
    /// Faux pour un fichier que NEXUS ne lit pas : autre que du texte, ou secret connu.
    pub is_readable: bool,
}

/// Contenu d'un dossier.
#[derive(Clone, PartialEq, Eq)]
pub struct FolderContent {
    pub entries: Vec<FileEntry>,
    /// Faux si le disque n'a pas donné tous les éléments.
    pub is_complete: bool,
}

/// Fichier ou dossier trouvé.
#[derive(Clone, PartialEq, Eq)]
pub struct FoundPlace {
    pub place: FilePlace,
    pub is_folder: bool,
}

/// Résultat d'une recherche.
#[derive(Clone, PartialEq, Eq)]
pub struct FoundFiles {
    pub places: Vec<FoundPlace>,
    /// Faux si tout n'a pas été parcouru, ou si d'autres fichiers correspondent.
    pub is_complete: bool,
}

/// Échec d'une lecture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FileError {
    /// Absent, ou hors de ce que le profil autorise : la différence n'est pas dite.
    #[error("fichier introuvable")]
    NotFound,
    #[error("ce n'est pas un fichier texte")]
    NotText,
    #[error("fichier trop gros")]
    TooLarge,
    /// Son nom est celui d'un fichier de mots de passe ou de clés.
    #[error("fichier de secrets")]
    Secret,
    #[error("fichiers indisponibles")]
    Unavailable,
}

/// Fichiers des dossiers autorisés. Tous les appels bloquent.
pub trait FileLibrary: Send + Sync {
    /// Contenu du dossier `place`, dossiers d'abord, puis par nom. `cancel` interrompt la lecture.
    ///
    /// # Errors
    ///
    /// [`FileError`] si ce n'est pas un dossier autorisé et lisible.
    fn list(
        &self,
        place: &FilePlace,
        cancel: &CancellationToken,
    ) -> Result<FolderContent, FileError>;

    /// Fichiers et dossiers de `folders` dont le nom contient tous les `words`, déjà passés par
    /// [`crate::folded`]. `cancel` interrompt le parcours.
    fn search(
        &self,
        folders: &[AllowedFolder],
        words: &[String],
        cancel: &CancellationToken,
    ) -> FoundFiles;

    /// Texte du fichier `place`, sans caractère invisible.
    ///
    /// # Errors
    ///
    /// [`FileError`] si le fichier n'est pas autorisé, pas du texte, trop gros ou secret.
    fn read(&self, place: &FilePlace) -> Result<String, FileError>;
}

/// Ce que l'agent atteint sur le PC.
#[derive(Clone)]
pub struct Computer {
    pub apps: Arc<dyn AppLauncher>,
    pub files: Arc<dyn FileLibrary>,
}

impl Computer {
    /// Rien à atteindre, quand seules les déclarations des outils comptent.
    #[must_use]
    pub fn none() -> Self {
        Self {
            apps: Arc::new(NoApplications),
            files: Arc::new(NoFiles),
        }
    }
}

struct NoFiles;

impl FileLibrary for NoFiles {
    fn list(
        &self,
        _place: &FilePlace,
        _cancel: &CancellationToken,
    ) -> Result<FolderContent, FileError> {
        Err(FileError::NotFound)
    }

    fn search(
        &self,
        _folders: &[AllowedFolder],
        _words: &[String],
        _cancel: &CancellationToken,
    ) -> FoundFiles {
        FoundFiles {
            places: Vec::new(),
            is_complete: true,
        }
    }

    fn read(&self, _place: &FilePlace) -> Result<String, FileError> {
        Err(FileError::NotFound)
    }
}
