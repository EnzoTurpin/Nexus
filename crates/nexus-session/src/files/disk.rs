//! Ce que la session demande à Windows pour ouvrir et ranger des fichiers sans être trompée.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use nexus_agent::{CancellationToken, FileError};
use nexus_documents::DocumentKind;

/// Ce que le système sait d'un fichier ou d'un dossier ouvert. Un chemin est personnel : pas de
/// `Debug`.
pub struct OpenedPath {
    /// Chemin réel, au même format que [`std::fs::canonicalize`].
    pub path: PathBuf,
    /// Nombre de noms qui mènent à ce même fichier (liens physiques).
    pub links: u32,
}

/// Opérations du système. Tous les appels bloquent.
pub trait DiskSystem: Send + Sync {
    /// Chemin réel de ce qui est ouvert.
    ///
    /// # Errors
    ///
    /// L'erreur du système.
    fn opened(&self, file: &File) -> io::Result<OpenedPath>;

    /// Ouvre le dossier `path` ; tant qu'il est tenu, ni lui ni ses parents ne peuvent être
    /// renommés, déplacés ou supprimés.
    ///
    /// # Errors
    ///
    /// L'erreur du système.
    fn hold_folder(&self, path: &Path) -> io::Result<File>;

    /// Ouvre le fichier `path` pour le modifier ; aucun autre programme ne peut l'écrire, le
    /// renommer ni le supprimer en même temps.
    ///
    /// # Errors
    ///
    /// L'erreur du système, par exemple si un programme l'utilise.
    fn open_alone(&self, path: &Path) -> io::Result<File>;

    /// Déplace ou renomme, sur le même disque, sans jamais remplacer `to`.
    ///
    /// # Errors
    ///
    /// L'erreur du système ; rien n'a bougé.
    fn move_without_replacing(&self, from: &Path, to: &Path) -> io::Result<()>;

    /// Met `path` (`C:\…`) à la corbeille, et refuse si elle ne peut pas le recevoir. `cancel` est relu
    /// juste avant.
    ///
    /// # Errors
    ///
    /// [`FileError`] ; l'élément est resté en place, sauf pour [`FileError::Deleted`].
    fn recycle(&self, path: &str, cancel: &CancellationToken) -> Result<(), FileError>;
}

/// Lecteur de PDF et de documents Word, tenu à l'écart de NEXUS : un document peut être piégé.
pub trait DocumentReader: Send + Sync {
    /// Texte de `document`. L'appel bloque ; `cancel` l'interrompt.
    ///
    /// # Errors
    ///
    /// [`FileError`] si le document est protégé, sans texte, trop long ou illisible.
    fn text(
        &self,
        kind: DocumentKind,
        document: Vec<u8>,
        cancel: &CancellationToken,
    ) -> Result<String, FileError>;
}
