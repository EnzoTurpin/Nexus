//! Sauvegarde quotidienne des bases (ADR-0024) : un dossier par jour, `2026-12-24`, qui contient
//! le registre et la base de chaque profil. Il s'écrit sous un autre nom, est relu, puis prend sa
//! date : ce que contient un dossier daté est toujours sain. Un profil dont la base manque ou est
//! abîmée n'y est pas, et sa dernière bonne copie n'est jamais effacée.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use jiff::civil::Date;
use rusqlite::{Connection, OpenFlags};

use crate::connection::applied_migrations;
use crate::error::StorageError;
use crate::installation::{Installation, folder_names};
use crate::paths::{profiles_folder, registry_path};
use crate::safety_copy::remove_if_present;

/// Dossier créé dans celui que choisit l'utilisateur ; les fichiers de l'agent l'évitent.
pub const BACKUP_FOLDER_NAME: &str = "Sauvegardes NEXUS";

/// Jours gardés dans chaque emplacement.
const KEPT_DAYS: usize = 7;
const LOCAL_FOLDER: &str = "sauvegardes";
const UNFINISHED: &str = "en-cours";
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Sauvegardes d'un emplacement, sur le PC ou dans le dossier choisi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backups {
    root: PathBuf,
}

impl Backups {
    /// Celles du dossier de données.
    #[must_use]
    pub fn local(data_dir: &Path) -> Self {
        Self {
            root: data_dir.join(LOCAL_FOLDER),
        }
    }

    /// Celles d'une installation dans le dossier `chosen` par l'utilisateur.
    #[must_use]
    pub fn in_folder(chosen: &Path, installation: &Installation) -> Self {
        Self {
            root: chosen.join(BACKUP_FOLDER_NAME).join(installation.as_str()),
        }
    }

    /// Crée le dossier des sauvegardes.
    ///
    /// # Errors
    ///
    /// [`StorageError::Io`] si l'emplacement refuse l'écriture.
    pub fn prepare(&self) -> Result<(), StorageError> {
        Ok(fs::create_dir_all(&self.root)?)
    }

    /// Vrai si le dossier des sauvegardes existe : un disque débranché, ou un autre disque branché
    /// sous la même lettre, ne l'a pas.
    #[must_use]
    pub fn is_reachable(&self) -> bool {
        self.root.is_dir()
    }

    /// Jours sauvegardés, le plus récent d'abord.
    ///
    /// # Errors
    ///
    /// [`StorageError::Io`] si le dossier existe mais ne se lit pas.
    pub fn days(&self) -> Result<Vec<Date>, StorageError> {
        let names = folder_names(&self.root)?;
        let mut days: Vec<Date> = names.iter().filter_map(|name| day_of(name)).collect();
        days.sort_unstable_by(|one, other| other.cmp(one));
        Ok(days)
    }

    /// Dernier jour sauvegardé jusqu'à `today` : une date à venir, laissée par une horloge fausse,
    /// cacherait un échec.
    ///
    /// # Errors
    ///
    /// [`StorageError::Io`] si le dossier existe mais ne se lit pas.
    pub fn last_day(&self, today: Date) -> Result<Option<Date>, StorageError> {
        Ok(self.days()?.into_iter().find(|day| *day <= today))
    }

    /// Sauvegarde les bases de `data_dir` pour `day`, puis efface les jours en trop. Rend faux si
    /// ce jour l'est déjà.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si le registre ne se copie pas ou si le disque manque de place : rien n'est
    /// gardé de ce passage. Un profil dont la base est abîmée est journalisé et laissé de côté, pour
    /// protéger encore les autres.
    pub fn save(&self, data_dir: &Path, day: Date) -> Result<bool, StorageError> {
        self.add(day, |target| {
            snapshot(&registry_path(data_dir), &registry_path(target))?;
            for (name, path) in databases(&profiles_folder(data_dir))? {
                let copy = profiles_folder(target).join(name);
                match snapshot(&path, &copy).and_then(|()| ensure_not_blank(&copy)) {
                    Err(error) if error.is_damage() => {
                        tracing::warn!(%error, "base d'un profil abîmée, non sauvegardée");
                        remove_if_present(&copy)?;
                    }
                    saved => saved?,
                }
            }
            Ok(())
        })
    }

    /// Recopie ici le jour `day` de `source`, puis efface les jours en trop. Rend faux s'il y est
    /// déjà.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la recopie échoue ou se relit abîmée : rien n'est gardé de ce passage.
    pub fn copy_from(&self, source: &Self, day: Date) -> Result<bool, StorageError> {
        let from = source.folder_of(day);
        self.add(day, |target| {
            copy_file(&registry_path(&from), &registry_path(target))?;
            for (name, path) in databases(&profiles_folder(&from))? {
                copy_file(&path, &profiles_folder(target).join(name))?;
            }
            Ok(())
        })
    }

    pub(crate) fn folder_of(&self, day: Date) -> PathBuf {
        self.root.join(day.to_string())
    }

    fn add(
        &self,
        day: Date,
        fill: impl FnOnce(&Path) -> Result<(), StorageError>,
    ) -> Result<bool, StorageError> {
        let finished = self.folder_of(day);
        if finished.is_dir() {
            return Ok(false);
        }
        let unfinished = self.root.join(UNFINISHED);
        remove_folder(&unfinished)?;
        fs::create_dir_all(profiles_folder(&unfinished))?;
        let filled = fill(&unfinished).and_then(|()| Ok(fs::rename(&unfinished, &finished)?));
        if let Err(error) = filled {
            if let Err(error) = remove_folder(&unfinished) {
                tracing::warn!(%error, "sauvegarde inachevée non effacée");
            }
            return Err(error);
        }
        self.remove_old_days(day)?;
        Ok(true)
    }

    /// Efface les jours au-delà des [`KEPT_DAYS`] derniers jusqu'à `today`. Si l'un d'eux a la
    /// dernière copie d'une base, qui manque ou est abîmée depuis, il ne garde qu'elle.
    fn remove_old_days(&self, today: Date) -> Result<(), StorageError> {
        let mut seen = BTreeSet::new();
        let days = self.days()?.into_iter().filter(|day| *day <= today);
        for (rank, day) in days.enumerate() {
            let folder = self.folder_of(day);
            let names = databases(&profiles_folder(&folder))?;
            let (last_copies, others): (Vec<_>, Vec<_>) = names
                .into_iter()
                .partition(|(name, _)| seen.insert(name.clone()));
            if rank < KEPT_DAYS {
                continue;
            }
            if last_copies.is_empty() {
                remove_folder(&folder)?;
            }
            for (_, copy) in others {
                remove_if_present(&copy)?;
            }
        }
        Ok(())
    }
}

/// Date d'un dossier de sauvegarde ; rien si son nom n'est pas exactement une date.
fn day_of(name: &str) -> Option<Date> {
    name.parse()
        .ok()
        .filter(|day: &Date| day.to_string() == name)
}

/// Bases `.sqlite` d'un dossier, avec leur nom ; aucune s'il n'existe pas encore.
fn databases(folder: &Path) -> Result<Vec<(String, PathBuf)>, StorageError> {
    let entries = match fs::read_dir(folder) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut found = Vec::new();
    for entry in entries {
        let path = entry?.path();
        let is_database = path
            .extension()
            .is_some_and(|extension| extension == "sqlite");
        if let Some(name) = path.file_name().and_then(|name| name.to_str())
            && is_database
        {
            found.push((name.to_owned(), path));
        }
    }
    Ok(found)
}

/// Copie une base, même ouverte ailleurs, journal WAL compris, puis relit la copie.
pub(crate) fn snapshot(database: &Path, target: &Path) -> Result<(), StorageError> {
    // Sans la création : une base absente est une erreur, pas une base vide à sauvegarder.
    let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    connection.busy_timeout(BUSY_TIMEOUT)?;
    let name = target
        .to_str()
        .ok_or_else(|| io::Error::from(ErrorKind::InvalidFilename))?;
    connection.execute("VACUUM INTO ?1", [name])?;
    check(target)
}

/// Recopie une base fermée, puis relit la copie.
pub(crate) fn copy_file(from: &Path, target: &Path) -> Result<(), StorageError> {
    fs::copy(from, target)?;
    settle(target)?;
    check(target)
}

/// Date une copie d'aujourd'hui, car Windows lui laisse la date de l'original, et l'écrit pour de bon :
/// une clé USB se retire sans prévenir.
pub(crate) fn settle(copy: &Path) -> io::Result<()> {
    let file = File::options().write(true).open(copy)?;
    file.set_modified(SystemTime::now())?;
    file.sync_all()
}

/// Refuse une base sans schéma : un fichier vidé par une panne s'ouvre comme une base neuve.
fn ensure_not_blank(copy: &Path) -> Result<(), StorageError> {
    let connection = Connection::open_with_flags(copy, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    if applied_migrations(&connection)? == 0 {
        return Err(StorageError::DamagedBackup);
    }
    Ok(())
}

/// Vérifie qu'une copie est une base saine.
fn check(copy: &Path) -> Result<(), StorageError> {
    let connection = Connection::open_with_flags(copy, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let verdict: String = connection.pragma_query_value(None, "quick_check", |row| row.get(0))?;
    if verdict == "ok" {
        Ok(())
    } else {
        Err(StorageError::DamagedBackup)
    }
}

fn remove_folder(path: &Path) -> io::Result<()> {
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;
