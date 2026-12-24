//! Sauvegarde quotidienne des bases (ADR-0024) : un dossier par jour, `2026-12-24`, qui contient
//! le registre et la base de chaque profil. Il s'écrit sous un autre nom, est relu, puis prend sa
//! date : un dossier daté est toujours complet.

use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::Duration;

use jiff::civil::Date;
use rusqlite::{Connection, OpenFlags};

use crate::error::StorageError;
use crate::paths::{profiles_folder, registry_path};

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

    /// Celles du dossier `chosen` par l'utilisateur.
    #[must_use]
    pub fn in_folder(chosen: &Path) -> Self {
        Self {
            root: chosen.join(BACKUP_FOLDER_NAME),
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
        let entries = match fs::read_dir(&self.root) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries?,
        };
        let mut days = Vec::new();
        for entry in entries {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                days.extend(entry.file_name().to_str().and_then(day_of));
            }
        }
        days.sort_unstable_by(|one, other| other.cmp(one));
        Ok(days)
    }

    /// Sauvegarde les bases de `data_dir` pour `day`, puis efface les jours en trop. Rend faux si
    /// ce jour l'est déjà.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si une base ne se copie pas ou si sa copie est abîmée : rien n'est gardé
    /// de ce passage.
    pub fn save(&self, data_dir: &Path, day: Date) -> Result<bool, StorageError> {
        self.add(day, |target| {
            snapshot(&registry_path(data_dir), &registry_path(target))?;
            for (name, path) in databases(&profiles_folder(data_dir))? {
                snapshot(&path, &profiles_folder(target).join(name))?;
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
        self.remove_old_days()?;
        Ok(true)
    }

    fn remove_old_days(&self) -> Result<(), StorageError> {
        for day in self.days()?.into_iter().skip(KEPT_DAYS) {
            remove_folder(&self.folder_of(day))?;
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
    // Une clé USB se retire sans prévenir : les octets sont sur le disque avant le nom définitif.
    File::options().write(true).open(target)?.sync_all()?;
    check(target)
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
mod tests {
    use jiff::ToSpan as _;
    use tempfile::TempDir;

    use super::*;
    use crate::connection::open_file;

    const TABLE: &str = "CREATE TABLE a (x INTEGER);";

    fn day(text: &str) -> Date {
        text.parse().expect("date valide")
    }

    /// Dossier de données avec un registre et la base d'un profil, qui reste ouverte.
    fn data() -> (TempDir, Connection) {
        let dir = TempDir::new().expect("dossier temporaire");
        drop(open_file(&registry_path(dir.path()), &[TABLE]).expect("registre"));
        let profile = open_file(&profiles_folder(dir.path()).join("melvyn.sqlite"), &[TABLE])
            .expect("base du profil");
        profile
            .execute("INSERT INTO a (x) VALUES (7)", [])
            .expect("ligne ajoutée");
        (dir, profile)
    }

    fn saved_rows(backups: &Backups, day: Date) -> i64 {
        let copy = profiles_folder(&backups.folder_of(day)).join("melvyn.sqlite");
        Connection::open(copy)
            .and_then(|copy| copy.query_row("SELECT count(*) FROM a", [], |row| row.get(0)))
            .expect("copie lue")
    }

    #[test]
    fn should_save_last_writes_when_profile_is_open() {
        // Arrange
        let (dir, _open) = data();
        let backups = Backups::local(dir.path());

        // Act
        let saved = backups.save(dir.path(), day("2026-12-24"));

        // Assert
        assert!(saved.is_ok_and(|saved| saved));
        assert_eq!(saved_rows(&backups, day("2026-12-24")), 1);
    }

    #[test]
    fn should_save_once_when_asked_twice_the_same_day() {
        // Arrange
        let (dir, _open) = data();
        let backups = Backups::local(dir.path());
        backups
            .save(dir.path(), day("2026-12-24"))
            .expect("sauvegardé");

        // Act
        let again = backups.save(dir.path(), day("2026-12-24"));

        // Assert
        assert!(again.is_ok_and(|saved| !saved));
    }

    #[test]
    fn should_keep_seven_last_days_when_more_are_saved() {
        // Arrange
        let (dir, _open) = data();
        let backups = Backups::local(dir.path());
        let first = day("2026-12-20");

        // Act
        for offset in 0..9 {
            backups
                .save(dir.path(), first + offset.days())
                .expect("sauvegardé");
        }

        // Assert
        let days = backups.days().expect("jours lus");
        assert_eq!(days.len(), KEPT_DAYS);
        assert_eq!(days.first(), Some(&day("2026-12-28")));
    }

    #[test]
    fn should_keep_nothing_when_a_database_is_damaged() {
        // Arrange
        let (dir, _open) = data();
        fs::write(
            profiles_folder(dir.path()).join("maman.sqlite"),
            "abîmé, pas une base",
        )
        .expect("fichier écrit");
        let backups = Backups::local(dir.path());

        // Act
        let saved = backups.save(dir.path(), day("2026-12-24"));

        // Assert
        assert!(saved.is_err());
        assert!(!backups.root.join(UNFINISHED).exists());
        assert_eq!(backups.days().expect("jours lus"), Vec::<Date>::new());
    }

    #[test]
    fn should_start_again_when_a_save_was_interrupted() {
        // Arrange
        let (dir, _open) = data();
        let backups = Backups::local(dir.path());
        let remains = backups.root.join(UNFINISHED);
        fs::create_dir_all(&remains).expect("reste créé");
        fs::write(remains.join("profiles.sqlite"), "à moitié").expect("reste écrit");

        // Act
        let saved = backups.save(dir.path(), day("2026-12-24"));

        // Assert
        assert!(saved.is_ok_and(|saved| saved));
    }

    #[test]
    fn should_copy_the_day_when_folder_is_chosen() {
        // Arrange
        let (dir, _open) = data();
        let key = TempDir::new().expect("clé USB");
        let local = Backups::local(dir.path());
        local
            .save(dir.path(), day("2026-12-24"))
            .expect("sauvegardé");
        let outside = Backups::in_folder(key.path());
        outside.prepare().expect("dossier créé");

        // Act
        let copied = outside.copy_from(&local, day("2026-12-24"));

        // Assert
        assert!(copied.is_ok_and(|copied| copied));
        assert_eq!(saved_rows(&outside, day("2026-12-24")), 1);
    }

    #[test]
    fn should_not_be_reachable_when_another_disk_has_the_letter() {
        // Arrange
        let other = TempDir::new().expect("autre disque");

        // Act
        let reachable = Backups::in_folder(other.path()).is_reachable();

        // Assert
        assert!(!reachable);
    }

    #[test]
    fn should_leave_other_folders_alone_when_days_are_listed() {
        // Arrange
        let (dir, _open) = data();
        let backups = Backups::local(dir.path());
        for name in ["photos", "20261224", "2026-12-24"] {
            fs::create_dir_all(backups.root.join(name)).expect("dossier créé");
        }

        // Act
        let days = backups.days().expect("jours lus");

        // Assert
        assert_eq!(days, [day("2026-12-24")]);
    }
}
