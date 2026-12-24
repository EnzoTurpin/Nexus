//! Restauration de la base d'un profil depuis une sauvegarde (ADR-0024). L'état remplacé est mis
//! de côté sept jours : se tromper de copie ne fait rien perdre.

use std::fs;
use std::path::Path;

use jiff::Timestamp;
use jiff::civil::Date;
use nexus_core::ProfileId;
use rusqlite::{Connection, OpenFlags};

use crate::backup::{Backups, copy_file, snapshot};
use crate::connection::applied_migrations;
use crate::error::StorageError;
use crate::paths::profile_path;
use crate::profile_store::MIGRATIONS;
use crate::registry::UnlockedProfile;
use crate::safety_copy::{REPLACED_SUFFIX, UNFINISHED_SUFFIX, remove_if_present, with_suffix};

impl Backups {
    /// Jours où la base du profil `id` est sauvegardée, le plus récent d'abord.
    ///
    /// # Errors
    ///
    /// [`StorageError::Io`] si le dossier des sauvegardes ne se lit pas.
    pub fn days_of(&self, id: &ProfileId) -> Result<Vec<Date>, StorageError> {
        let mut days = self.days()?;
        days.retain(|day| profile_path(&self.folder_of(*day), id).is_file());
        Ok(days)
    }

    /// Remplace la base du profil déverrouillé par sa copie du jour `day`. Aucune connexion ne doit
    /// être ouverte sur elle.
    ///
    /// La copie est d'abord écrite et relue à côté, puis l'état actuel est mis de côté ; la base ne
    /// change qu'à la fin, d'un seul coup.
    ///
    /// # Errors
    ///
    /// [`StorageError::BackupMissing`] sans copie ce jour-là, [`StorageError::DamagedBackup`] si
    /// elle est abîmée, [`StorageError::SchemaTooNew`] si une version plus récente de NEXUS l'a
    /// écrite, ou disque en échec : la base est alors inchangée.
    pub fn restore(
        &self,
        data_dir: &Path,
        day: Date,
        unlocked: &UnlockedProfile,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        let copy = profile_path(&self.folder_of(day), unlocked.id());
        if !copy.is_file() {
            return Err(StorageError::BackupMissing);
        }
        let database = profile_path(data_dir, unlocked.id());
        let incoming = with_suffix(&database, UNFINISHED_SUFFIX);
        remove_if_present(&incoming)?;
        let replaced = copy_file(&copy, &incoming)
            .and_then(|()| check_profile(&incoming))
            .and_then(|()| set_aside(&database, now))
            .and_then(|()| replace(&incoming, &database));
        if replaced.is_err()
            && let Err(error) = remove_if_present(&incoming)
        {
            tracing::warn!(%error, "copie à restaurer non effacée");
        }
        replaced
    }
}

/// Vérifie que `path` est la base d'un profil, lisible par cette version de NEXUS.
fn check_profile(path: &Path) -> Result<(), StorageError> {
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let version = applied_migrations(&connection)?;
    if version > MIGRATIONS.len() {
        return Err(StorageError::SchemaTooNew);
    }
    let has_conversations: bool = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'conversations')",
        [],
        |row| row.get(0),
    )?;
    if version == 0 || !has_conversations {
        return Err(StorageError::DamagedBackup);
    }
    Ok(())
}

/// Copie l'état actuel sous un nom daté. Une base abîmée est recopiée telle quelle : c'est
/// peut-être la raison de la restauration.
fn set_aside(database: &Path, now: Timestamp) -> Result<(), StorageError> {
    if !database.exists() {
        return Ok(());
    }
    let aside = with_suffix(
        database,
        &format!(".{}{REPLACED_SUFFIX}", now.as_millisecond()),
    );
    if let Err(error) = snapshot(database, &aside) {
        tracing::warn!(%error, "base abîmée : mise de côté telle quelle");
        fs::copy(database, &aside)?;
        let journal = with_suffix(database, "-wal");
        if journal.exists() {
            fs::copy(journal, with_suffix(&aside, "-wal"))?;
        }
    }
    Ok(())
}

/// Met `incoming` à la place de `database`, dont les journaux ne doivent pas s'appliquer à elle.
fn replace(incoming: &Path, database: &Path) -> Result<(), StorageError> {
    for journal in ["-wal", "-shm"] {
        remove_if_present(&with_suffix(database, journal))?;
    }
    fs::rename(incoming, database)?;
    tracing::info!("profil restauré depuis une sauvegarde");
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use nexus_core::Profile;
    use tempfile::TempDir;

    use super::*;
    use crate::paths::profiles_folder;
    use crate::{PinCheck, ProfileRegistry, ProfileStore};

    const DAY: &str = "2026-12-24";

    fn day() -> Date {
        DAY.parse().expect("date valide")
    }

    fn now() -> Timestamp {
        "2026-12-24T10:00:00Z".parse().expect("instant valide")
    }

    /// Profil dont la copie du jour contient la note « avant », et la base la note « après ».
    fn saved_then_changed() -> (TempDir, UnlockedProfile, Backups) {
        let dir = TempDir::new().expect("dossier temporaire");
        let mut registry = ProfileRegistry::open(dir.path()).expect("registre");
        let id: ProfileId = "melvyn".parse().expect("identifiant");
        let profile = Profile::new(id.clone(), "Melvyn".parse().expect("nom"));
        registry.create(&profile, now()).expect("profil créé");
        let PinCheck::Unlocked(unlocked) = registry.verify_pin(&id, "", now()).expect("vérifié")
        else {
            panic!("profil sans PIN");
        };
        let backups = Backups::local(dir.path());
        write_note(dir.path(), &unlocked, "avant");
        backups.save(dir.path(), day()).expect("sauvegardé");
        write_note(dir.path(), &unlocked, "après");
        (dir, unlocked, backups)
    }

    fn write_note(data_dir: &Path, unlocked: &UnlockedProfile, text: &str) {
        ProfileStore::open(data_dir, unlocked)
            .and_then(|mut store| store.create_note(text, now()))
            .expect("note écrite");
    }

    fn notes(path: &Path) -> i64 {
        Connection::open(path)
            .and_then(|base| base.query_row("SELECT count(*) FROM notes", [], |row| row.get(0)))
            .expect("notes comptées")
    }

    fn database(dir: &TempDir) -> PathBuf {
        profiles_folder(dir.path()).join("melvyn.sqlite")
    }

    /// États mis de côté.
    fn set_aside_files(dir: &TempDir) -> Vec<PathBuf> {
        fs::read_dir(profiles_folder(dir.path()))
            .expect("dossier lu")
            .map(|entry| entry.expect("entrée lue").path())
            .filter(|path| path.to_string_lossy().ends_with(REPLACED_SUFFIX))
            .collect()
    }

    #[test]
    fn should_bring_back_saved_state_when_restored() {
        // Arrange
        let (dir, unlocked, backups) = saved_then_changed();

        // Act
        let restored = backups.restore(dir.path(), day(), &unlocked, now());

        // Assert
        assert!(restored.is_ok());
        assert_eq!(notes(&database(&dir)), 1);
    }

    #[test]
    fn should_set_current_state_aside_when_restored() {
        // Arrange
        let (dir, unlocked, backups) = saved_then_changed();

        // Act
        backups
            .restore(dir.path(), day(), &unlocked, now())
            .expect("restauré");

        // Assert
        let aside: Vec<i64> = set_aside_files(&dir)
            .iter()
            .map(|path| notes(path))
            .collect();
        assert_eq!(aside, [2]);
    }

    #[test]
    fn should_keep_each_state_aside_when_restored_twice() {
        // Arrange
        let (dir, unlocked, backups) = saved_then_changed();
        backups
            .restore(dir.path(), day(), &unlocked, now())
            .expect("restauré");
        let later = "2026-12-24T10:05:00Z".parse().expect("instant valide");

        // Act
        backups
            .restore(dir.path(), day(), &unlocked, later)
            .expect("restauré de nouveau");

        // Assert
        assert_eq!(set_aside_files(&dir).len(), 2);
    }

    #[test]
    fn should_restore_when_current_database_is_damaged() {
        // Arrange
        let (dir, unlocked, backups) = saved_then_changed();
        fs::write(database(&dir), "abîmé, pas une base").expect("base abîmée");

        // Act
        let restored = backups.restore(dir.path(), day(), &unlocked, now());

        // Assert
        assert!(restored.is_ok());
        assert_eq!(notes(&database(&dir)), 1);
    }

    #[test]
    fn should_not_open_empty_profile_when_its_database_disappeared() {
        // Arrange
        let (dir, unlocked, _backups) = saved_then_changed();
        fs::remove_file(database(&dir)).expect("base perdue");

        // Act
        let opened = ProfileStore::open(dir.path(), &unlocked);

        // Assert
        assert!(matches!(opened, Err(StorageError::DatabaseMissing)));
    }

    #[test]
    fn should_restore_when_current_database_disappeared() {
        // Arrange
        let (dir, unlocked, backups) = saved_then_changed();
        fs::remove_file(database(&dir)).expect("base perdue");

        // Act
        let restored = backups.restore(dir.path(), day(), &unlocked, now());

        // Assert
        assert!(restored.is_ok());
        assert_eq!(notes(&database(&dir)), 1);
    }

    #[test]
    fn should_change_nothing_when_copy_is_damaged() {
        // Arrange
        let (dir, unlocked, backups) = saved_then_changed();
        let copy = profile_path(&backups.folder_of(day()), unlocked.id());
        fs::write(copy, "abîmé, pas une base").expect("copie abîmée");

        // Act
        let restored = backups.restore(dir.path(), day(), &unlocked, now());

        // Assert
        assert!(restored.is_err());
        assert_eq!(notes(&database(&dir)), 2);
        assert!(!with_suffix(&database(&dir), UNFINISHED_SUFFIX).exists());
    }

    #[test]
    fn should_refuse_copy_when_it_is_not_a_profile() {
        // Arrange
        let (dir, unlocked, backups) = saved_then_changed();
        let folder = backups.folder_of(day());
        fs::copy(
            crate::paths::registry_path(&folder),
            profile_path(&folder, unlocked.id()),
        )
        .expect("registre à la place du profil");

        // Act
        let restored = backups.restore(dir.path(), day(), &unlocked, now());

        // Assert
        assert!(matches!(restored, Err(StorageError::DamagedBackup)));
    }

    #[test]
    fn should_refuse_when_no_copy_exists_that_day() {
        // Arrange
        let (dir, unlocked, backups) = saved_then_changed();
        let other = "2026-12-01".parse().expect("date valide");

        // Act
        let restored = backups.restore(dir.path(), other, &unlocked, now());

        // Assert
        assert!(matches!(restored, Err(StorageError::BackupMissing)));
    }

    #[test]
    fn should_list_only_days_of_the_profile() {
        // Arrange
        let (_dir, unlocked, backups) = saved_then_changed();
        let absent: ProfileId = "maman".parse().expect("identifiant");

        // Act
        let days = (
            backups.days_of(unlocked.id()).expect("jours lus"),
            backups.days_of(&absent).expect("jours lus"),
        );

        // Assert
        assert_eq!(days, (vec![day()], Vec::new()));
    }
}
