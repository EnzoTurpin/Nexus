use jiff::ToSpan as _;
use tempfile::TempDir;

use super::*;
use crate::connection::open_file;
use crate::installation::installations_in;

const TABLE: &str = "CREATE TABLE a (x INTEGER);";

fn installation(letter: char) -> Installation {
    Installation::parse(&letter.to_string().repeat(16)).expect("nom valide")
}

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
fn should_still_save_others_when_a_database_is_damaged() {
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
    assert!(saved.is_ok_and(|saved| saved));
    assert_eq!(saved_rows(&backups, day("2026-12-24")), 1);
    let damaged = profiles_folder(&backups.folder_of(day("2026-12-24"))).join("maman.sqlite");
    assert!(!damaged.exists());
}

#[test]
fn should_keep_nothing_when_registry_is_missing() {
    // Arrange
    let dir = TempDir::new().expect("dossier vide");
    let backups = Backups::local(dir.path());

    // Act
    let saved = backups.save(dir.path(), day("2026-12-24"));

    // Assert
    assert!(saved.is_err());
    assert!(!backups.root.join(UNFINISHED).exists());
    assert_eq!(backups.days().expect("jours lus"), Vec::<Date>::new());
}

#[test]
fn should_keep_last_good_copy_when_a_database_disappears() {
    // Arrange
    let (dir, open) = data();
    let backups = Backups::local(dir.path());
    let first = day("2026-12-01");
    backups.save(dir.path(), first).expect("sauvegardé");
    drop(open);
    fs::remove_file(profiles_folder(dir.path()).join("melvyn.sqlite")).expect("base perdue");

    // Act
    for offset in 1..10 {
        backups
            .save(dir.path(), first + offset.days())
            .expect("sauvegardé");
    }

    // Assert
    assert_eq!(saved_rows(&backups, first), 1);
    assert_eq!(backups.days().expect("jours lus").len(), KEPT_DAYS + 1);
}

#[test]
fn should_ignore_future_day_when_clock_was_wrong() {
    // Arrange
    let (dir, _open) = data();
    let backups = Backups::local(dir.path());
    for offset in 0..KEPT_DAYS {
        let wrong = day("2036-01-01") + i64::try_from(offset).expect("petit").days();
        backups.save(dir.path(), wrong).expect("sauvegardé");
    }
    let today = day("2026-12-24");

    // Act
    backups.save(dir.path(), today).expect("sauvegardé");

    // Assert
    assert_eq!(backups.last_day(today).expect("jour lu"), Some(today));
}

#[test]
fn should_not_mix_installations_when_they_share_a_disk() {
    // Arrange
    let (dir, _open) = data();
    let key = TempDir::new().expect("clé USB");
    let local = Backups::local(dir.path());
    local
        .save(dir.path(), day("2026-12-24"))
        .expect("sauvegardé");
    let one = Backups::in_folder(key.path(), &installation('a'));
    let other = Backups::in_folder(key.path(), &installation('b'));
    one.copy_from(&local, day("2026-12-24")).expect("recopié");

    // Act
    let copied = other.copy_from(&local, day("2026-12-24"));

    // Assert
    assert!(copied.is_ok_and(|copied| copied));
    assert_eq!(installations_in(key.path()).expect("lues").len(), 2);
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
    let outside = Backups::in_folder(key.path(), &installation('a'));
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
    let reachable = Backups::in_folder(other.path(), &installation('a')).is_reachable();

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

#[test]
fn should_keep_only_needed_copy_when_day_is_old() {
    // Arrange
    let (dir, open) = data();
    let other =
        open_file(&profiles_folder(dir.path()).join("maman.sqlite"), &[TABLE]).expect("autre base");
    let backups = Backups::local(dir.path());
    let first = day("2026-12-01");
    backups.save(dir.path(), first).expect("sauvegardé");
    drop((open, other));
    fs::remove_file(profiles_folder(dir.path()).join("melvyn.sqlite")).expect("base perdue");

    // Act
    for offset in 1..10 {
        backups
            .save(dir.path(), first + offset.days())
            .expect("sauvegardé");
    }

    // Assert
    let kept = databases(&profiles_folder(&backups.folder_of(first))).expect("copies lues");
    let names: Vec<String> = kept.into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["melvyn.sqlite"]);
}

#[test]
fn should_not_save_database_when_it_was_emptied() {
    // Arrange
    let (dir, _open) = data();
    fs::write(profiles_folder(dir.path()).join("maman.sqlite"), "").expect("base vidée");
    let backups = Backups::local(dir.path());

    // Act
    backups
        .save(dir.path(), day("2026-12-24"))
        .expect("sauvegardé");

    // Assert
    let emptied = profiles_folder(&backups.folder_of(day("2026-12-24"))).join("maman.sqlite");
    assert!(!emptied.exists());
}
