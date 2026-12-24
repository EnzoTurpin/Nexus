use std::time::{Duration, SystemTime};

use nexus_core::{MicroUsd, Profile, RoutineSchedule};
use tempfile::TempDir;

use super::*;
use crate::paths::profiles_folder;
use crate::{PinCheck, ProfileRegistry, ProfileStore, RoutineDraft};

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

/// Écrit `sql` dans la base ou une copie.
fn change(path: &Path, sql: &str) {
    Connection::open(path)
        .and_then(|base| base.execute_batch(sql))
        .expect("base modifiée");
}

fn values(path: &Path, sql: &str) -> Vec<String> {
    let base = Connection::open(path).expect("base ouverte");
    let mut statement = base.prepare(sql).expect("requête valide");
    let rows = statement.query_map([], |row| row.get(0)).expect("lues");
    rows.collect::<Result<_, _>>().expect("valeurs lues")
}

#[test]
fn should_not_bring_back_withdrawn_folder_when_restored() {
    // Arrange
    let (dir, unlocked, backups) = saved_then_changed();
    let copy = profile_path(&backups.folder_of(day()), unlocked.id());
    change(
        &copy,
        "INSERT INTO allowed_folders (path, added_at_ms) VALUES ('D:\\Papiers', 1);\
         INSERT INTO refused_sites VALUES ('ancien.fr', 1);",
    );
    change(
        &database(&dir),
        "INSERT INTO allowed_folders (path, added_at_ms) VALUES ('D:\\Photos', 1);\
         INSERT INTO refused_sites VALUES ('recent.fr', 1);",
    );

    // Act
    backups
        .restore(dir.path(), day(), &unlocked, now())
        .expect("restauré");

    // Assert
    let base = database(&dir);
    assert_eq!(
        values(&base, "SELECT path FROM allowed_folders"),
        ["D:\\Photos"]
    );
    assert_eq!(
        values(&base, "SELECT site FROM refused_sites ORDER BY site"),
        ["ancien.fr", "recent.fr"]
    );
}

#[test]
fn should_allow_no_folder_when_current_database_is_damaged() {
    // Arrange
    let (dir, unlocked, backups) = saved_then_changed();
    let copy = profile_path(&backups.folder_of(day()), unlocked.id());
    change(
        &copy,
        "INSERT INTO allowed_folders (path, added_at_ms) VALUES ('D:\\Papiers', 1);",
    );
    fs::write(database(&dir), "abîmé, pas une base").expect("base abîmée");

    // Act
    backups
        .restore(dir.path(), day(), &unlocked, now())
        .expect("restauré");

    // Assert
    let allowed = values(&database(&dir), "SELECT path FROM allowed_folders");
    assert_eq!(allowed, Vec::<String>::new());
}

#[test]
fn should_refuse_copy_when_its_audit_protection_was_removed() {
    // Arrange
    let (dir, unlocked, backups) = saved_then_changed();
    let copy = profile_path(&backups.folder_of(day()), unlocked.id());
    change(&copy, "DROP TRIGGER audit_log_no_delete;");

    // Act
    let restored = backups.restore(dir.path(), day(), &unlocked, now());

    // Assert
    assert!(matches!(restored, Err(StorageError::DamagedBackup)));
}

#[test]
fn should_date_damaged_state_of_today_when_set_aside() {
    // Arrange
    let (dir, unlocked, backups) = saved_then_changed();
    let base = database(&dir);
    fs::write(&base, "abîmé, pas une base").expect("base abîmée");
    let month_ago = SystemTime::now() - Duration::from_secs(30 * 24 * 60 * 60);
    fs::File::options()
        .write(true)
        .open(&base)
        .and_then(|file| file.set_modified(month_ago))
        .expect("date changée");

    // Act
    backups
        .restore(dir.path(), day(), &unlocked, now())
        .expect("restauré");

    // Assert
    crate::remove_expired_copies(dir.path(), SystemTime::now()).expect("copies triées");
    assert_eq!(set_aside_files(&dir).len(), 1);
}

#[test]
fn should_not_open_empty_profile_when_its_database_was_emptied() {
    // Arrange
    let (dir, unlocked, _backups) = saved_then_changed();
    fs::write(database(&dir), "").expect("base vidée");

    // Act
    let opened = ProfileStore::open(dir.path(), &unlocked);

    // Assert
    assert!(matches!(opened, Err(StorageError::DatabaseMissing)));
}

#[test]
fn should_refuse_copy_when_a_trigger_hides_behind_a_reserved_name() {
    // Arrange
    let (dir, unlocked, backups) = saved_then_changed();
    let copy = profile_path(&backups.folder_of(day()), unlocked.id());
    change(
        &copy,
        "PRAGMA writable_schema = ON; \
         INSERT INTO sqlite_schema (type, name, tbl_name, rootpage, sql) VALUES ('trigger', \
         'sqlite_x', 'notes', 0, 'CREATE TRIGGER sqlite_x AFTER INSERT ON notes BEGIN \
         INSERT INTO allowed_folders (path, added_at_ms) VALUES (''D:\\Papiers'', 1); END');",
    );

    // Act
    let restored = backups.restore(dir.path(), day(), &unlocked, now());

    // Assert
    assert!(matches!(restored, Err(StorageError::DamagedBackup)));
}

#[test]
fn should_suspend_routines_when_restored() {
    // Arrange
    let (dir, unlocked, backups) = saved_then_changed();
    let draft = RoutineDraft {
        text: "Résume ma journée".to_owned(),
        schedule: RoutineSchedule::new(1, 480).expect("horaire valide"),
        cap: MicroUsd::from_micros(150_000),
    };
    ProfileStore::open(dir.path(), &unlocked)
        .and_then(|mut store| store.add_routine(&unlocked, &draft, now()))
        .expect("routine ajoutée");
    let tomorrow = day().tomorrow().expect("date valide");
    backups.save(dir.path(), tomorrow).expect("sauvegardé");

    // Act
    backups
        .restore(dir.path(), tomorrow, &unlocked, now())
        .expect("restauré");

    // Assert
    let active = values(&database(&dir), "SELECT CAST(active AS TEXT) FROM routines");
    assert_eq!(active, ["0"]);
}
