//! Copie d'une base avant sa migration (ADR-0006) : une migration fautive ne doit rien faire perdre.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use rusqlite::Connection;

use crate::error::StorageError;
use crate::paths::profiles_folder;

/// Au-delà, la copie est effacée : un souvenir oublié par l'utilisateur ne doit pas y survivre.
const KEPT: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// Au-delà, une copie inachevée est un reste d'une panne, pas une copie en train de s'écrire.
const UNFINISHED_KEPT: Duration = Duration::from_secs(60 * 60);

const COPY_SUFFIX: &str = ".avant-migration";
pub(crate) const UNFINISHED_SUFFIX: &str = ".copie-en-cours";
/// État d'un profil avant sa restauration (ADR-0024) : `melvyn.sqlite.1766570400000.avant-restauration`.
pub(crate) const REPLACED_SUFFIX: &str = ".avant-restauration";

pub(crate) fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Copie la base ouverte sur `database`, journal WAL compris, à la place de la copie précédente.
///
/// La copie s'écrit à côté puis prend son nom : une panne au milieu garde la précédente.
pub(crate) fn save(connection: &Connection, database: &Path) -> Result<(), StorageError> {
    let unfinished = with_suffix(database, UNFINISHED_SUFFIX);
    remove_if_present(&unfinished)?;
    let written = write(connection, &unfinished, &with_suffix(database, COPY_SUFFIX));
    if written.is_err()
        && let Err(error) = remove_if_present(&unfinished)
    {
        tracing::warn!(%error, "copie inachevée non effacée");
    }
    written
}

fn write(connection: &Connection, unfinished: &Path, copy: &Path) -> Result<(), StorageError> {
    let target = unfinished
        .to_str()
        .ok_or_else(|| io::Error::from(ErrorKind::InvalidFilename))?;
    connection.execute("VACUUM INTO ?1", [target])?;
    fs::rename(unfinished, copy)?;
    tracing::info!("base copiée avant sa migration");
    Ok(())
}

/// Efface les copies de plus de sept jours à l'instant `now`, celle du registre comme celles des
/// profils, même jamais rouverts. Une copie qui résiste est journalisée : elle sera reprise au
/// passage suivant.
///
/// # Errors
///
/// [`StorageError::Io`] si un dossier des bases est illisible.
pub fn remove_expired_copies(data_dir: &Path, now: SystemTime) -> Result<(), StorageError> {
    for folder in [data_dir.to_owned(), profiles_folder(data_dir)] {
        let entries = match fs::read_dir(&folder) {
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            entries => entries?,
        };
        for entry in entries {
            if let Err(error) = remove_if_expired(&entry?.path(), now) {
                tracing::warn!(%error, "ancienne copie d'une base non effacée");
            }
        }
    }
    Ok(())
}

fn remove_if_expired(path: &Path, now: SystemTime) -> io::Result<()> {
    let Some(kept) = kept_for(path) else {
        return Ok(());
    };
    // Une date à venir (horloge reculée) laisse la copie en place.
    let age = now.duration_since(fs::metadata(path)?.modified()?);
    if age.is_ok_and(|age| age > kept) {
        remove_if_present(path)?;
    }
    Ok(())
}

/// Durée de vie de `path` si c'est une copie de base, `None` pour tout autre fichier.
fn kept_for(path: &Path) -> Option<Duration> {
    let name = path.file_name()?.to_str()?;
    let is_copy = |suffix: &str| {
        name.strip_suffix(suffix)
            .is_some_and(|base| base.ends_with(".sqlite"))
    };
    let is_replaced = [REPLACED_SUFFIX.to_owned(), format!("{REPLACED_SUFFIX}-wal")]
        .iter()
        .any(|suffix| name.ends_with(suffix.as_str()) && name.contains(".sqlite."));
    if is_copy(COPY_SUFFIX) || is_replaced {
        Some(KEPT)
    } else if is_copy(UNFINISHED_SUFFIX) {
        Some(UNFINISHED_KEPT)
    } else {
        None
    }
}

pub(crate) fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::connection::open_file;

    /// Chemin de la copie de `database`.
    fn copy_path(database: &Path) -> PathBuf {
        with_suffix(database, COPY_SUFFIX)
    }

    const V1: &str = "CREATE TABLE a (x INTEGER);";
    const V2: &str = "DELETE FROM a;";

    /// Base en version 1 avec une ligne, refermée.
    fn first_version(dir: &TempDir) -> PathBuf {
        let path = dir.path().join("melvyn.sqlite");
        let connection = open_file(&path, &[V1]).expect("base v1");
        connection
            .execute("INSERT INTO a (x) VALUES (7)", [])
            .expect("ligne ajoutée");
        path
    }

    fn rows(connection: &Connection) -> i64 {
        connection
            .query_row("SELECT count(*) FROM a", [], |row| row.get(0))
            .expect("lignes comptées")
    }

    #[test]
    fn should_keep_old_content_when_migration_loses_it() {
        // Arrange
        let dir = TempDir::new().expect("dossier temporaire");
        let path = first_version(&dir);

        // Act
        let migrated = open_file(&path, &[V1, V2]).expect("base v2");

        // Assert
        let copy = open_file(&copy_path(&path), &[V1]).expect("copie encore en version 1");
        assert_eq!((rows(&migrated), rows(&copy)), (0, 1));
    }

    #[test]
    fn should_not_copy_when_database_is_new_or_up_to_date() {
        // Arrange
        let dir = TempDir::new().expect("dossier temporaire");
        let path = first_version(&dir);

        // Act
        drop(open_file(&path, &[V1]).expect("base rouverte"));

        // Assert
        assert!(!copy_path(&path).exists());
    }

    #[test]
    fn should_replace_previous_copy_when_migrated_again() {
        // Arrange
        let dir = TempDir::new().expect("dossier temporaire");
        let path = first_version(&dir);
        drop(open_file(&path, &[V1, V2]).expect("base v2"));

        // Act
        drop(open_file(&path, &[V1, V2, V2]).expect("base v3"));

        // Assert
        let copy = open_file(&copy_path(&path), &[V1, V2]).expect("copie en version 2");
        assert_eq!(rows(&copy), 0);
    }

    #[test]
    fn should_not_migrate_when_copy_is_impossible() {
        // Arrange : un dossier occupe la place de la copie.
        let dir = TempDir::new().expect("dossier temporaire");
        let path = first_version(&dir);
        fs::create_dir(copy_path(&path)).expect("dossier créé");

        // Act
        let result = open_file(&path, &[V1, V2]);

        // Assert
        assert!(result.is_err());
        let kept = Connection::open(&path).expect("base lue");
        assert_eq!(rows(&kept), 1);
    }

    #[test]
    fn should_keep_first_copy_when_migration_stops_half_way() {
        // Arrange
        let dir = TempDir::new().expect("dossier temporaire");
        let path = first_version(&dir);
        let broken = [V1, V2, "INVALIDE;"];
        let _failed = open_file(&path, &broken);

        // Act
        let _failed_again = open_file(&path, &broken);

        // Assert
        let copy = open_file(&copy_path(&path), &[V1]).expect("copie encore en version 1");
        assert_eq!(rows(&copy), 1);
    }

    #[test]
    fn should_leave_no_unfinished_copy_when_save_fails() {
        // Arrange : un dossier occupe la place de la copie.
        let dir = TempDir::new().expect("dossier temporaire");
        let path = first_version(&dir);
        fs::create_dir(copy_path(&path)).expect("dossier créé");

        // Act
        let _failed = open_file(&path, &[V1, V2]);

        // Assert
        assert!(!with_suffix(&path, UNFINISHED_SUFFIX).exists());
    }

    /// Écrit un fichier et rend l'instant où il a l'âge `age`.
    fn file_aged(path: &Path, age: Duration) -> SystemTime {
        fs::create_dir_all(path.parent().expect("dossier parent")).expect("dossier créé");
        fs::write(path, "contenu").expect("fichier écrit");
        let written = fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .expect("date lue");
        written + age
    }

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn should_remove_copies_when_older_than_a_week() {
        // Arrange
        let dir = TempDir::new().expect("dossier temporaire");
        let registry = dir.path().join("profiles.sqlite.avant-migration");
        let profile = dir.path().join("profiles/melvyn.sqlite.avant-migration");
        file_aged(&registry, KEPT);
        let now = file_aged(&profile, KEPT + SECOND);

        // Act
        remove_expired_copies(dir.path(), now).expect("copies triées");

        // Assert
        assert_eq!((registry.exists(), profile.exists()), (false, false));
    }

    #[test]
    fn should_keep_copy_when_a_week_old() {
        // Arrange
        let dir = TempDir::new().expect("dossier temporaire");
        let copy = dir.path().join("profiles/melvyn.sqlite.avant-migration");
        let now = file_aged(&copy, KEPT);

        // Act
        remove_expired_copies(dir.path(), now).expect("copies triées");

        // Assert
        assert!(copy.exists());
    }

    #[test]
    fn should_remove_unfinished_copy_when_older_than_an_hour() {
        // Arrange
        let dir = TempDir::new().expect("dossier temporaire");
        let unfinished = dir.path().join("profiles/melvyn.sqlite.copie-en-cours");
        let now = file_aged(&unfinished, UNFINISHED_KEPT + SECOND);

        // Act
        remove_expired_copies(dir.path(), now).expect("copies triées");

        // Assert
        assert!(!unfinished.exists());
    }

    #[test]
    fn should_remove_replaced_state_when_older_than_a_week() {
        // Arrange
        let dir = TempDir::new().expect("dossier temporaire");
        let replaced = dir
            .path()
            .join("profiles/melvyn.sqlite.1766570400000.avant-restauration");
        let now = file_aged(&replaced, KEPT + SECOND);

        // Act
        remove_expired_copies(dir.path(), now).expect("copies triées");

        // Assert
        assert!(!replaced.exists());
    }

    #[test]
    fn should_never_remove_database_when_old() {
        // Arrange
        let dir = TempDir::new().expect("dossier temporaire");
        let database = dir.path().join("profiles/melvyn.sqlite");
        let now = file_aged(&database, KEPT * 10);

        // Act
        remove_expired_copies(dir.path(), now).expect("copies triées");

        // Assert
        assert!(database.exists());
    }
}
