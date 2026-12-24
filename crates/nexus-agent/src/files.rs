//! Fichiers que l'agent peut lire et ranger (ADR-0018). L'agent ne connaît pas le disque : la session lui
//! donne une [`FileLibrary`], qui revérifie chaque chemin.

use std::sync::Arc;
use std::time::SystemTime;

use jiff::Timestamp;
use nexus_storage::AllowedFolder;
use tokio_util::sync::CancellationToken;

use crate::applications::{AppLauncher, NoApplications};
use crate::control::{NoWindows, WindowPilot};
use crate::screen::{NoScreen, ScreenCapturer};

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
    /// Faux pour un fichier que NEXUS ne lit pas : son format, sa taille ou son nom l'exclut.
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

/// Changement demandé dans les dossiers autorisés.
#[derive(Clone, PartialEq, Eq)]
pub enum FileChange {
    CreateFolder(FilePlace),
    CreateFile {
        place: FilePlace,
        text: String,
    },
    /// Renommer, déplacer ou les deux : `to` comprend le nouveau nom.
    Move {
        from: FilePlace,
        to: FilePlace,
    },
    /// Remplacer l'unique passage `old` par `new` ; un `old` vide ajoute `new` à la fin.
    Edit {
        place: FilePlace,
        old: String,
        new: String,
    },
    /// Mettre à la corbeille.
    Trash(FilePlace),
}

/// Ce qui distingue deux éléments successifs au même endroit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileStamp {
    pub created: SystemTime,
    /// Absente pour un dossier : son contenu peut bouger sans qu'il change d'identité.
    pub modified: Option<SystemTime>,
    pub size: u64,
}

/// Ce que fera un changement vérifié : de quoi le montrer à l'utilisateur, puis s'assurer que rien
/// n'a bougé depuis.
#[derive(Clone, PartialEq, Eq)]
pub struct CheckedChange {
    /// Chemin complet de l'élément.
    pub path: String,
    /// Chemin complet après un déplacement.
    pub destination: Option<String>,
    pub is_folder: bool,
    /// Dates et taille de l'élément existant, pour ne pas agir sur un autre qui aurait pris sa place.
    pub stamp: Option<FileStamp>,
    /// Contenu d'un fichier à modifier.
    pub before: Option<Arc<[u8]>>,
}

/// Échec d'une lecture ou d'un changement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FileError {
    /// Absent, ou hors de ce que le profil autorise : la différence n'est pas dite.
    #[error("fichier introuvable")]
    NotFound,
    #[error("ce n'est pas un fichier texte")]
    NotText,
    #[error("fichier trop gros")]
    TooLarge,
    #[error("document protégé par un mot de passe")]
    Protected,
    /// Le plus souvent, des pages scannées.
    #[error("document sans texte")]
    NoText,
    /// Document abîmé, piégé, ou trop long à lire.
    #[error("document illisible")]
    Unreadable,
    /// Son nom est celui d'un fichier de mots de passe ou de clés.
    #[error("fichier de secrets")]
    Secret,
    /// Un autre nom mène au même fichier, peut-être hors des dossiers autorisés.
    #[error("fichier à plusieurs noms")]
    Linked,
    #[error("un élément porte déjà ce nom")]
    Exists,
    #[error("nom refusé")]
    BadName,
    /// Le type du fichier ne se crée ou ne se modifie pas, ou changerait.
    #[error("type de fichier refusé")]
    NotWritable,
    /// Dossier autorisé lui-même, ou dossier déplacé dans son propre contenu.
    #[error("emplacement impossible")]
    Destination,
    #[error("déplacement vers un autre disque")]
    OtherDisk,
    /// Le passage à remplacer est absent, ou présent plusieurs fois.
    #[error("passage absent ou répété")]
    NotUnique,
    /// Le texte ne peut pas s'écrire dans l'encodage du fichier.
    #[error("encodage incompatible")]
    Encoding,
    #[error("pas de corbeille pour cet élément")]
    NoRecycleBin,
    /// Windows l'a supprimé pour de bon au lieu de le mettre à la corbeille.
    #[error("élément supprimé sans passer par la corbeille")]
    Deleted,
    /// Le dossier contient un fichier de secrets ou des données d'applications.
    #[error("dossier contenant des secrets")]
    HoldsSecret,
    /// Tout le contenu du dossier n'a pas pu être vérifié.
    #[error("dossier trop grand ou illisible")]
    Unverified,
    #[error("chemin trop long pour la corbeille")]
    PathTooLong,
    /// L'écriture a échoué et l'ancien contenu n'a pas pu être remis.
    #[error("fichier abîmé par une écriture interrompue")]
    Damaged,
    #[error("fichier modifié entre-temps")]
    Changed,
    /// Un autre programme l'utilise.
    #[error("fichier déjà ouvert")]
    Busy,
    /// Lecture seule, ou droits insuffisants.
    #[error("accès refusé par Windows")]
    Denied,
    /// L'arrêt d'urgence est arrivé avant : rien n'a changé.
    #[error("changement annulé")]
    Cancelled,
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

    /// Texte du fichier `place`, sans caractère invisible. `cancel` interrompt la lecture.
    ///
    /// # Errors
    ///
    /// [`FileError`] si le fichier n'est pas autorisé, illisible, trop gros ou secret.
    fn read(&self, place: &FilePlace, cancel: &CancellationToken) -> Result<String, FileError>;

    /// Vérifie `change` et dit ce qu'il fera, sans rien modifier.
    ///
    /// # Errors
    ///
    /// [`FileError`] si le changement est refusé ou impossible.
    fn check(&self, change: &FileChange) -> Result<CheckedChange, FileError>;

    /// Exécute `change` s'il fait toujours exactement ce que dit `shown`. `cancel` est relu juste
    /// avant d'agir.
    ///
    /// # Errors
    ///
    /// [`FileError`] ; [`FileError::Changed`] si quelque chose a bougé.
    fn apply(
        &self,
        change: &FileChange,
        shown: &CheckedChange,
        cancel: &CancellationToken,
    ) -> Result<(), FileError>;
}

/// Ce que l'agent atteint sur le PC.
#[derive(Clone)]
pub struct Computer {
    pub apps: Arc<dyn AppLauncher>,
    pub files: Arc<dyn FileLibrary>,
    pub screen: Arc<dyn ScreenCapturer>,
    pub windows: Arc<dyn WindowPilot>,
}

impl Computer {
    /// Rien à atteindre, quand seules les déclarations des outils comptent.
    #[must_use]
    pub fn none() -> Self {
        Self {
            apps: Arc::new(NoApplications),
            files: Arc::new(NoFiles),
            screen: Arc::new(NoScreen),
            windows: Arc::new(NoWindows),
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

    fn read(&self, _place: &FilePlace, _cancel: &CancellationToken) -> Result<String, FileError> {
        Err(FileError::NotFound)
    }

    fn check(&self, _change: &FileChange) -> Result<CheckedChange, FileError> {
        Err(FileError::NotFound)
    }

    fn apply(
        &self,
        _change: &FileChange,
        _shown: &CheckedChange,
        _cancel: &CancellationToken,
    ) -> Result<(), FileError> {
        Err(FileError::NotFound)
    }
}
