//! Fichiers : chemin réel d'un fichier ouvert, et déplacement qui n'écrase jamais rien.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::{OsStrExt as _, OsStringExt as _};
use std::os::windows::fs::OpenOptionsExt as _;
use std::os::windows::io::AsRawHandle as _;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{HANDLE, WIN32_ERROR};
use windows::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, FILE_SHARE_READ, FILE_SHARE_WRITE,
    GETFINALPATHNAMEBYHANDLE_FLAGS, GetFileInformationByHandle, GetFinalPathNameByHandleW,
    MOVE_FILE_FLAGS, MoveFileExW,
};
use windows::core::PCWSTR;

/// Longueur maximale d'un chemin de Windows, zéro final compris.
const MAX_WIDE_PATH: usize = 32_768;

/// Ce que Windows sait d'un fichier ou d'un dossier ouvert. Un chemin est personnel : pas de
/// `Debug`.
pub struct OpenedFile {
    /// Chemin réel, au format `\\?\C:\…`.
    pub path: PathBuf,
    /// Nombre de noms qui mènent à ce même fichier (liens physiques).
    pub links: u32,
}

/// Lit le chemin réel et le nombre de liens de `file`. Contrairement à un chemin résolu avant
/// l'ouverture, celui-ci désigne forcément ce qui est ouvert.
///
/// # Errors
///
/// L'erreur de Windows, sans le chemin.
pub fn opened_file(file: &File) -> io::Result<OpenedFile> {
    let handle = HANDLE(file.as_raw_handle());
    let mut buffer = vec![0_u16; MAX_WIDE_PATH];
    // SAFETY: `file` garde le descripteur ouvert, et `buffer` vit pendant l'appel avec sa taille.
    let length = unsafe {
        GetFinalPathNameByHandleW(handle, &mut buffer, GETFINALPATHNAMEBYHANDLE_FLAGS(0))
    };
    let length = usize::try_from(length).map_err(io::Error::other)?;
    if length == 0 {
        return Err(io::Error::last_os_error());
    }
    let path = buffer
        .get(..length)
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidFilename))?;
    let mut information = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: le descripteur est ouvert et `information` vit pendant l'appel.
    unsafe { GetFileInformationByHandle(handle, &raw mut information) }
        .map_err(|e| io_error(&e))?;
    Ok(OpenedFile {
        path: PathBuf::from(std::ffi::OsString::from_wide(path)),
        links: information.nNumberOfLinks,
    })
}

/// Ouvre le dossier `path` sans partager sa suppression : tant qu'il est ouvert, Windows refuse de
/// le renommer, de le déplacer ou de le supprimer, lui et les dossiers qui le contiennent.
///
/// # Errors
///
/// L'erreur de Windows.
pub fn hold_folder(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0)
        // Sans cette option, Windows n'ouvre pas un dossier.
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(path)
}

/// Ouvre le fichier `path` en lecture et en écriture ; les autres programmes peuvent seulement le
/// lire en même temps.
///
/// # Errors
///
/// L'erreur de Windows, par exemple si un programme l'écrit déjà.
pub fn open_alone(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .share_mode(FILE_SHARE_READ.0)
        .open(path)
}

/// Déplace ou renomme `from` en `to`, sur le même disque. Contrairement à [`std::fs::rename`],
/// échoue si `to` existe : la vérification et le déplacement ne font qu'un.
///
/// # Errors
///
/// [`io::ErrorKind::AlreadyExists`] si `to` existe, [`io::ErrorKind::CrossesDevices`] d'un disque à
/// l'autre, sinon l'erreur de Windows.
pub fn move_without_replacing(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = (wide(from)?, wide(to)?);
    // SAFETY: les deux chaînes finissent par zéro et vivent pendant l'appel.
    unsafe {
        MoveFileExW(
            PCWSTR(from.as_ptr()),
            PCWSTR(to.as_ptr()),
            MOVE_FILE_FLAGS(0),
        )
    }
    .map_err(|error| io_error(&error))
}

/// Chaîne de Windows terminée par zéro ; un zéro au milieu couperait le chemin.
fn wide(path: &Path) -> io::Result<Vec<u16>> {
    let mut text: Vec<u16> = path.as_os_str().encode_wide().collect();
    if text.contains(&0) {
        return Err(io::Error::from(io::ErrorKind::InvalidFilename));
    }
    text.push(0);
    Ok(text)
}

/// Erreur d'entrée-sortie équivalente, dont la nature (`kind`) reste lisible.
fn io_error(error: &windows::core::Error) -> io::Error {
    match WIN32_ERROR::from_error(error) {
        Some(code) => io::Error::from_raw_os_error(code.0.cast_signed()),
        None => io::Error::other(format!("{:?}", error.code())),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn should_give_real_path_when_file_opened_with_other_case() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        fs::write(dir.path().join("Note.txt"), "a").expect("fichier écrit");
        let file = File::open(dir.path().join("NOTE.TXT")).expect("fichier ouvert");

        // Act
        let opened = opened_file(&file).expect("fichier décrit");

        // Assert
        let expected = fs::canonicalize(dir.path().join("Note.txt")).expect("chemin réel");
        assert!(opened.path == expected && opened.links == 1);
    }

    #[test]
    fn should_count_two_links_when_file_has_a_hard_link() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        fs::write(dir.path().join("a.txt"), "a").expect("fichier écrit");
        fs::hard_link(dir.path().join("a.txt"), dir.path().join("b.txt")).expect("lien créé");
        let file = File::open(dir.path().join("b.txt")).expect("fichier ouvert");

        // Act
        let opened = opened_file(&file).expect("fichier décrit");

        // Assert
        assert_eq!(opened.links, 2);
    }

    #[test]
    fn should_keep_both_files_when_destination_exists() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        let (from, to) = (dir.path().join("a.txt"), dir.path().join("b.txt"));
        fs::write(&from, "a").expect("fichier écrit");
        fs::write(&to, "b").expect("fichier écrit");

        // Act
        let moved = move_without_replacing(&from, &to);

        // Assert
        assert!(moved.is_err_and(|error| error.kind() == io::ErrorKind::AlreadyExists));
        assert_eq!(fs::read(&from).expect("source lue"), b"a");
        assert_eq!(fs::read(&to).expect("cible lue"), b"b");
    }

    #[test]
    fn should_move_folder_with_its_content_when_destination_is_free() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        fs::create_dir(dir.path().join("ancien")).expect("dossier créé");
        fs::write(dir.path().join("ancien").join("a.txt"), "a").expect("fichier écrit");

        // Act
        let moved = move_without_replacing(&dir.path().join("ancien"), &dir.path().join("neuf"));

        // Assert
        assert!(moved.is_ok());
        assert!(dir.path().join("neuf").join("a.txt").is_file());
    }

    #[test]
    fn should_block_renaming_when_folder_inside_is_held() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        fs::create_dir_all(dir.path().join("a").join("b")).expect("dossiers créés");
        let held = hold_folder(&dir.path().join("a").join("b")).expect("dossier tenu");

        // Act
        let while_held = fs::rename(dir.path().join("a"), dir.path().join("c"));
        drop(held);
        let after = fs::rename(dir.path().join("a"), dir.path().join("c"));

        // Assert
        assert_eq!((while_held.is_err(), after.is_ok()), (true, true));
    }

    #[test]
    fn should_block_other_writers_when_file_is_opened_alone() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        let path = dir.path().join("a.txt");
        fs::write(&path, "a").expect("fichier écrit");
        let _file = open_alone(&path).expect("fichier ouvert");

        // Act
        let written = fs::write(&path, "b");

        // Assert
        assert!(written.is_err());
    }

    #[test]
    fn should_refuse_path_when_it_holds_a_null() {
        // Arrange
        let path = Path::new("a\0b");

        // Act
        let text = wide(path);

        // Assert
        assert!(text.is_err());
    }
}
