//! Rangement des dossiers autorisés (ADR-0018, D5). Une vérification dit ce que le changement fera,
//! pour la montrer à l'utilisateur ; elle est refaite, à l'identique, juste avant d'agir. Pendant
//! l'action, les dossiers concernés sont tenus ouverts : aucun programme ne peut les remplacer.

use std::fs::File;
use std::fs::Metadata;
use std::io::{Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};

use nexus_agent::{CancellationToken, CheckedChange, FileChange, FileError, FilePlace, FileStamp};

use super::{Checked, GuardedFiles, MAX_FILE_BYTES, disk_error, edit, names, readable};
use crate::folder_filter::accepted;

/// Éléments vérifiés au plus dans un dossier à déplacer ou à jeter.
const MAX_INSPECTED: usize = 20_000;

/// Longueur de chemin que la corbeille de Windows accepte, zéro final exclu.
const MAX_SHELL_PATH: usize = 259;

impl GuardedFiles {
    pub(super) fn check_change(&self, change: &FileChange) -> Result<CheckedChange, FileError> {
        let protected = self.folders.protected();
        match change {
            FileChange::CreateFolder(place) => {
                let checked = self.free_place(place, &protected)?;
                Ok(described(checked.ordinary, true))
            }
            FileChange::CreateFile { place, .. } => {
                let checked = self.free_place(place, &protected)?;
                readable::check_writable(&checked.ordinary)?;
                ensure_inert(&checked.ordinary)?;
                Ok(described(checked.ordinary, false))
            }
            FileChange::Move { from, to } => self.check_move(from, to, &protected),
            FileChange::Edit { place, old, new } => {
                let checked = self.check_place(place, &protected)?;
                readable::check_writable(&checked.ordinary)?;
                let before = self.bytes(&checked, MAX_FILE_BYTES)?;
                new_content(&before, old, new)?;
                Ok(CheckedChange {
                    before: Some(before.into()),
                    ..described(checked.ordinary, false)
                })
            }
            FileChange::Trash(place) => {
                let (checked, metadata) = self.existing(place, &protected)?;
                if checked.ordinary.encode_utf16().count() > MAX_SHELL_PATH {
                    return Err(FileError::PathTooLong);
                }
                stamped(checked.ordinary, &metadata)
            }
        }
    }

    fn check_move(
        &self,
        from: &FilePlace,
        to: &FilePlace,
        protected: &[PathBuf],
    ) -> Result<CheckedChange, FileError> {
        let (source, metadata) = self.existing(from, protected)?;
        let is_folder = metadata.is_dir();
        let target = self.new_place(to, protected)?;
        let (old, new) = (&source.ordinary, &target.ordinary);
        // Changer seulement la casse d'un nom garde le même élément.
        let is_same = old.to_lowercase() == new.to_lowercase();
        if old == new {
            return Err(FileError::Exists);
        }
        if !is_same {
            ensure_free(&target.resolved)?;
            if is_folder && crate::folder_filter::covers(old, new) {
                return Err(FileError::Destination);
            }
        }
        // Un texte renommé en `.bat` deviendrait un programme.
        if !is_folder && extension(old) != extension(new) {
            return Err(FileError::NotWritable);
        }
        // Garder un nom déjà en place ne crée rien.
        if from.inside.last() != to.inside.last() {
            ensure_inert(new)?;
        }
        readable::check_movable(new)?;
        Ok(CheckedChange {
            destination: Some(target.ordinary),
            ..stamped(source.ordinary, &metadata)?
        })
    }

    /// Élément à déplacer ou à jeter. Le dossier autorisé lui-même ne bouge pas. Un fichier de
    /// secrets non plus, même au fond d'un dossier : renommé, il deviendrait lisible.
    fn existing(
        &self,
        place: &FilePlace,
        protected: &[PathBuf],
    ) -> Result<(Checked, Metadata), FileError> {
        if place.inside.is_empty() {
            return Err(FileError::Destination);
        }
        let checked = self.check_place(place, protected)?;
        readable::check_movable(&checked.ordinary)?;
        let metadata = std::fs::metadata(&checked.resolved).map_err(|error| disk_error(&error))?;
        if metadata.is_dir() {
            inspect(&checked.resolved)?;
        }
        Ok((checked, metadata))
    }

    /// Endroit où rien n'existe encore, dans un dossier qui existe.
    fn free_place(&self, place: &FilePlace, protected: &[PathBuf]) -> Result<Checked, FileError> {
        let checked = self.new_place(place, protected)?;
        ensure_free(&checked.resolved)?;
        readable::check_name(&checked.ordinary)?;
        Ok(checked)
    }

    fn new_place(&self, place: &FilePlace, protected: &[PathBuf]) -> Result<Checked, FileError> {
        let (name, parents) = place.inside.split_last().ok_or(FileError::Destination)?;
        if !names::is_new_name(name) {
            return Err(FileError::BadName);
        }
        let parent = FilePlace {
            folder: place.folder.clone(),
            inside: parents.to_vec(),
        };
        let parent = self.check_place(&parent, protected)?;
        if !parent.resolved.is_dir() {
            return Err(FileError::NotFound);
        }
        let resolved = parent.resolved.join(name);
        let ordinary = accepted(&resolved, protected).ok_or(FileError::BadName)?;
        Ok(Checked { resolved, ordinary })
    }

    pub(super) fn apply_change(
        &self,
        change: &FileChange,
        shown: &CheckedChange,
        cancel: &CancellationToken,
    ) -> Result<(), FileError> {
        let path = verbatim(&shown.path);
        let destination = shown.destination.as_deref().map(verbatim);
        let _held = self.hold_parents([Some(&path), destination.as_ref()])?;
        // Refaite une fois les dossiers tenus : plus rien ne peut changer leur chemin.
        if self.check_change(change)? != *shown {
            return Err(FileError::Changed);
        }
        if cancel.is_cancelled() {
            return Err(FileError::Cancelled);
        }
        match change {
            FileChange::CreateFolder(_) => {
                std::fs::create_dir(&path).map_err(|error| disk_error(&error))
            }
            FileChange::CreateFile { text, .. } => create_file(&path, text),
            FileChange::Move { .. } => {
                let destination = destination.ok_or(FileError::Destination)?;
                let moved = self.disk.move_without_replacing(&path, &destination);
                moved.map_err(|error| disk_error(&error))
            }
            FileChange::Edit { old, new, .. } => self.edit(&path, shown, old, new),
            FileChange::Trash(_) => self.disk.recycle(&shown.path, cancel),
        }
    }

    /// Tient ouvert le dossier de chaque chemin, après avoir vérifié que c'est bien lui.
    fn hold_parents(&self, paths: [Option<&PathBuf>; 2]) -> Result<Vec<File>, FileError> {
        let parents = paths.into_iter().flatten().filter_map(|path| path.parent());
        parents
            .map(|parent| {
                let held = self.disk.hold_folder(parent);
                let held = held.map_err(|error| disk_error(&error))?;
                self.ensure_opened(&held, parent)?;
                Ok(held)
            })
            .collect()
    }

    fn edit(
        &self,
        path: &Path,
        shown: &CheckedChange,
        old: &str,
        new: &str,
    ) -> Result<(), FileError> {
        let opened = self.disk.open_alone(path);
        let mut file = opened.map_err(|error| disk_error(&error))?;
        let before = self.content(&file, path, MAX_FILE_BYTES)?;
        if shown.before.as_deref() != Some(before.as_slice()) {
            return Err(FileError::Changed);
        }
        let after = new_content(&before, old, new)?;
        let Err(error) = overwrite(&mut file, before.len(), &after) else {
            return Ok(());
        };
        // L'ancien texte est encore en mémoire : il est remis.
        if let Err(error) = overwrite(&mut file, before.len(), &before) {
            tracing::error!(kind = ?error.kind(), "ancien contenu non remis");
            return Err(FileError::Damaged);
        }
        Err(disk_error(&error))
    }
}

fn described(path: String, is_folder: bool) -> CheckedChange {
    CheckedChange {
        path,
        destination: None,
        is_folder,
        stamp: None,
        before: None,
    }
}

fn stamped(path: String, metadata: &Metadata) -> Result<CheckedChange, FileError> {
    let is_folder = metadata.is_dir();
    let created = metadata.created().map_err(|error| disk_error(&error))?;
    let modified = metadata.modified().map_err(|error| disk_error(&error))?;
    let stamp = FileStamp {
        created,
        modified: (!is_folder).then_some(modified),
        size: if is_folder { 0 } else { metadata.len() },
    };
    Ok(CheckedChange {
        stamp: Some(stamp),
        ..described(path, is_folder)
    })
}

/// Parcourt tout le dossier, éléments cachés compris, et refuse s'il contient un secret ou si tout
/// n'a pas pu être vu. Les liens ne sont pas suivis : ils partent sans ce qu'ils désignent.
fn inspect(folder: &Path) -> Result<(), FileError> {
    let mut waiting = vec![folder.to_owned()];
    let mut seen = 0;
    while let Some(folder) = waiting.pop() {
        for item in std::fs::read_dir(&folder).map_err(|error| unverified(&error))? {
            let item = item.map_err(|error| unverified(&error))?;
            seen += 1;
            if seen > MAX_INSPECTED {
                return Err(FileError::Unverified);
            }
            let name = item.file_name();
            let name = name.to_str().ok_or(FileError::Unverified)?;
            readable::check_movable(name).map_err(|_secret| FileError::HoldsSecret)?;
            if item
                .file_type()
                .map_err(|error| unverified(&error))?
                .is_dir()
            {
                waiting.push(item.path());
            }
        }
    }
    Ok(())
}

fn unverified(error: &std::io::Error) -> FileError {
    tracing::warn!(kind = ?error.kind(), "contenu d'un dossier non vérifié");
    FileError::Unverified
}

/// Refuse de créer un fichier dont un outil de développement exécuterait le contenu.
fn ensure_inert(path: &str) -> Result<(), FileError> {
    let name = path.rsplit('\\').next().unwrap_or(path);
    if names::is_executed(name) {
        return Err(FileError::NotWritable);
    }
    Ok(())
}

/// Le préfixe `\\?\` fait prendre le chemin tel quel par Windows, comme celui qui a été vérifié.
fn verbatim(ordinary: &str) -> PathBuf {
    PathBuf::from(format!(r"\\?\{ordinary}"))
}

fn extension(path: &str) -> Option<String> {
    let extension = Path::new(path).extension()?;
    Some(extension.to_string_lossy().to_lowercase())
}

/// Contenu modifié, dans la limite de ce que NEXUS sait relire.
fn new_content(before: &[u8], old: &str, new: &str) -> Result<Vec<u8>, FileError> {
    let after = edit::edited(before, old, new)?;
    if after.len() as u64 > MAX_FILE_BYTES {
        return Err(FileError::TooLarge);
    }
    Ok(after)
}

fn ensure_free(path: &Path) -> Result<(), FileError> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => Err(FileError::Exists),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(disk_error(&error)),
    }
}

/// Crée le fichier ; rien n'est écrasé, même s'il vient d'apparaître. Un fichier resté incomplet,
/// disque plein par exemple, est retiré.
fn create_file(path: &Path, text: &str) -> Result<(), FileError> {
    let mut file = File::create_new(path).map_err(|error| disk_error(&error))?;
    let written = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    written.map_err(|error| {
        if let Err(error) = std::fs::remove_file(path) {
            tracing::warn!(kind = ?error.kind(), "fichier incomplet non retiré");
        }
        disk_error(&error)
    })
}

/// Remplace tout le contenu. Le fichier est agrandi d'abord : un disque plein se voit avant que
/// l'ancien texte soit touché.
fn overwrite(file: &mut File, before: usize, after: &[u8]) -> std::io::Result<()> {
    if after.len() > before {
        file.set_len(after.len() as u64)?;
    }
    file.seek(SeekFrom::Start(0))?;
    file.write_all(after)?;
    file.set_len(after.len() as u64)?;
    file.sync_all()
}
