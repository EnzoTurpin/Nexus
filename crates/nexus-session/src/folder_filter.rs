//! Filtre des dossiers qu'un profil peut ouvrir à NEXUS (ADR-0018, D2). Les chemins comparés sont
//! déjà résolus par le système : sans raccourci, nom court ni `..`.

use std::path::{Path, PathBuf};

use nexus_agent::confirmation::is_hidden_character;
use nexus_storage::BACKUP_FOLDER_NAME;

/// Longueur maximale d'un chemin de dossier, en caractères.
const MAX_PATH_CHARS: usize = 1_000;

/// Dossiers de Windows et des programmes, à la racine d'un disque. Les noms en `$` le sont aussi.
const SYSTEM_FOLDERS: &[&str] = &[
    "boot",
    "documents and settings",
    "efi",
    "msocache",
    "perflogs",
    "program files",
    "program files (x86)",
    "programdata",
    "recovery",
    "system volume information",
    "windows",
    "windows.old",
    "windowsapps",
];

/// Chemin ordinaire (`C:\…`) de `resolved`, si NEXUS peut y travailler ; rien pour un disque
/// entier, un partage réseau, un dossier du système, de configuration ou de `protected`, ou un
/// dossier qui en contient un.
pub(crate) fn accepted(resolved: &Path, protected: &[PathBuf]) -> Option<String> {
    let path = ordinary(resolved)?;
    let folders = parts(&path)?;
    let allowed = path.chars().count() <= MAX_PATH_CHARS
        && folders.iter().all(|folder| has_plain_name(folder))
        && !is_system(&folders)
        && !protected
            .iter()
            .filter_map(|folder| ordinary(folder))
            .any(|folder| covers(&folder, &path) || covers(&path, &folder));
    allowed.then_some(path)
}

/// Vrai si `inner` est `outer` ou l'un de ses sous-dossiers, casse ignorée.
pub(crate) fn covers(outer: &str, inner: &str) -> bool {
    let (outer, inner) = (outer.to_lowercase(), inner.to_lowercase());
    inner
        .strip_prefix(outer.trim_end_matches('\\'))
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('\\'))
}

/// Retire le préfixe `\\?\` que Windows met aux chemins résolus.
pub(crate) fn ordinary(path: &Path) -> Option<String> {
    let path = path.to_str()?;
    Some(path.strip_prefix(r"\\?\").unwrap_or(path).to_owned())
}

/// Dossiers successifs après `X:\` ; rien si le chemin n'est pas sur un disque du PC, ou s'il
/// désigne le disque entier.
fn parts(path: &str) -> Option<Vec<String>> {
    let (drive, rest) = path.split_once(r":\")?;
    let is_letter = drive.len() == 1 && drive.chars().all(|letter| letter.is_ascii_alphabetic());
    (is_letter && !rest.is_empty())
        .then(|| rest.to_lowercase().split('\\').map(str::to_owned).collect())
}

/// Un nom en `.` (`.ssh`, `.aws`) est un dossier de configuration. Un point ou une espace à la fin
/// désigne un autre dossier une fois le préfixe `\\?\` retiré.
pub(crate) fn has_plain_name(folder: &str) -> bool {
    !folder.is_empty()
        && !folder.starts_with('.')
        && !folder.ends_with(['.', ' '])
        && !folder.chars().any(|character| {
            r":/\".contains(character) || character.is_control() || is_hidden_character(character)
        })
}

fn is_system(folders: &[String]) -> bool {
    let names: Vec<&str> = folders.iter().map(String::as_str).collect();
    match names.as_slice() {
        // Le dossier d'un utilisateur contient les données de ses applications.
        ["users"] | ["users", _] => true,
        [first, ..] => {
            first.starts_with('$')
                || SYSTEM_FOLDERS.contains(first)
                // Partout, même dans une sauvegarde : il garde des mots de passe et des sessions.
                || names.contains(&"appdata")
                // Les conversations de tous les profils.
                || names.contains(&BACKUP_FOLDER_NAME.to_lowercase().as_str())
        }
        [] => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(paths: &[&str], protected: &[PathBuf]) -> Vec<String> {
        let kept = paths
            .iter()
            .filter_map(|path| accepted(Path::new(path), protected));
        kept.collect()
    }

    #[test]
    fn should_accept_ordinary_folders_when_checked() {
        // Arrange
        let folders = [
            r"C:\Users\Melvyn\Documents",
            r"C:\Users\Melvyn\OneDrive\Études",
            r"D:\Photos",
            r"D:\Windowsill",
        ];

        // Act
        let accepted: Vec<String> = folders
            .iter()
            .filter_map(|path| accepted(Path::new(path), &[]))
            .collect();

        // Assert
        assert_eq!(accepted, folders);
    }

    #[test]
    fn should_drop_verbatim_prefix_when_accepted() {
        // Act
        let path = accepted(Path::new(r"\\?\D:\Photos"), &[]);

        // Assert
        assert_eq!(path.as_deref(), Some(r"D:\Photos"));
    }

    #[test]
    fn should_refuse_system_folders_when_checked() {
        // Arrange
        let folders = [
            r"C:\",
            r"C:\Windows",
            r"c:\WINDOWS\System32",
            r"C:\Program Files\NEXUS",
            r"C:\Program Files (x86)",
            r"C:\ProgramData\x",
            r"D:\$RECYCLE.BIN",
            r"C:\Users",
            r"C:\Users\Melvyn",
            r"C:\Users\Melvyn\AppData\Roaming\x",
            r"D:\Sauvegarde\Melvyn\AppData\Local",
            r"E:\Sauvegardes NEXUS",
            r"E:\Sauvegardes NEXUS\2026-12-24",
        ];

        // Act
        let kept = refused(&folders, &[]);

        // Assert
        assert!(kept.is_empty(), "acceptés : {kept:?}");
    }

    #[test]
    fn should_refuse_unusual_paths_when_checked() {
        // Arrange
        let folders = [
            r"\\serveur\partage",
            r"\\?\UNC\serveur\partage",
            r"\\?\Volume{0000}\x",
            r"Documents",
            r"D:Photos",
            r"D:\Photos\.ssh",
            r"D:\Photos ",
            r"D:\Photos.",
            r"D:\Photos\..\x",
            "D:\\Photos\u{202E}",
        ];

        // Act
        let kept = refused(&folders, &[]);

        // Assert
        assert!(kept.is_empty(), "acceptés : {kept:?}");
    }

    #[test]
    fn should_refuse_folder_when_it_touches_a_protected_one() {
        // Arrange
        let protected = [PathBuf::from(r"\\?\D:\Données\NEXUS")];

        // Act
        let kept = refused(
            &[
                r"D:\Données",
                r"d:\données\nexus",
                r"D:\Données\NEXUS\profiles",
            ],
            &protected,
        );

        // Assert
        assert!(kept.is_empty(), "acceptés : {kept:?}");
    }

    #[test]
    fn should_tell_neighbour_apart_when_names_share_a_prefix() {
        // Act
        let covered = covers(r"D:\Photos", r"D:\Photos 2024");

        // Assert
        assert!(!covered);
    }
}
