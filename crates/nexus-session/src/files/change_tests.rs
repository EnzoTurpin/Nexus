//! Tests du rangement, sur un vrai dossier. La corbeille est remplacée par un dossier voisin : celle
//! de l'utilisateur n'est pas touchée.

use std::fs;

use nexus_agent::{CancellationToken, CheckedChange, FileChange, FileError};

use super::bench::Fixture;

fn create(fixture: &Fixture, inside: &[&str], text: &str) -> FileChange {
    FileChange::CreateFile {
        place: fixture.place(inside),
        text: text.to_owned(),
    }
}

fn relocate(fixture: &Fixture, from: &[&str], to: &[&str]) -> FileChange {
    FileChange::Move {
        from: fixture.place(from),
        to: fixture.place(to),
    }
}

fn edit(fixture: &Fixture, inside: &[&str], old: &str, new: &str) -> FileChange {
    FileChange::Edit {
        place: fixture.place(inside),
        old: old.to_owned(),
        new: new.to_owned(),
    }
}

/// Vérifie puis exécute `change`.
fn run(fixture: &Fixture, change: &FileChange) -> Result<(), FileError> {
    let checked = fixture.check(change)?;
    fixture.apply(change, &checked, &CancellationToken::new())
}

/// Refus de `change` dès la vérification.
fn refusal(fixture: &Fixture, change: &FileChange) -> Option<FileError> {
    fixture.check(change).err()
}

fn content(fixture: &Fixture, path: &str) -> Option<String> {
    fs::read_to_string(fixture.path(path)).ok()
}

#[test]
fn should_create_folder_and_file_when_names_are_free() {
    // Arrange
    let fixture = Fixture::new();
    let folder = FileChange::CreateFolder(fixture.place(&["Factures"]));
    let file = create(&fixture, &["Factures", "edf.txt"], "87 €");

    // Act
    let done = [run(&fixture, &folder), run(&fixture, &file)];

    // Assert
    assert_eq!(done, [Ok(()), Ok(())]);
    let written = content(&fixture, "Documents/Factures/edf.txt");
    assert_eq!(written.as_deref(), Some("87 €"));
}

#[test]
fn should_give_full_path_when_change_is_checked() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/a.txt", "a");

    // Act
    let checked = fixture.check(&relocate(&fixture, &["a.txt"], &["b.txt"]));

    // Assert
    let checked = checked.unwrap_or_else(|error| panic!("vérifié : {error}"));
    let root = fixture.root();
    assert_eq!(checked.path, format!(r"{root}\a.txt"));
    assert_eq!(checked.destination, Some(format!(r"{root}\b.txt")));
}

#[test]
fn should_refuse_creation_when_name_is_taken() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/a.txt", "ancien");

    // Act
    let refused = refusal(&fixture, &create(&fixture, &["A.TXT"], "nouveau"));

    // Assert
    assert_eq!(refused, Some(FileError::Exists));
}

#[test]
fn should_refuse_creation_when_file_could_run() {
    // Arrange
    let fixture = Fixture::new();
    let names = ["a.bat", "a.ps1", "a.html", "a.js", "a.exe", "a.ini", "a"];

    // Act
    let refused = names.map(|name| refusal(&fixture, &create(&fixture, &[name], "x")));

    // Assert
    assert_eq!(refused, [Some(FileError::NotWritable); 7]);
}

#[test]
fn should_refuse_creation_when_name_is_not_allowed() {
    // Arrange
    let fixture = Fixture::new();
    let names = ["nul.txt", "a.txt:flux.txt", "..", "AppData"];

    // Act
    let refused = names.map(|name| {
        let folder = FileChange::CreateFolder(fixture.place(&[name]));
        refusal(&fixture, &folder)
    });

    // Assert
    assert_eq!(refused, [Some(FileError::BadName); 4]);
}

#[test]
fn should_move_file_when_destination_is_free() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/a.txt", "a");
    fixture.write("Documents/Rangé/autre.txt", "b");

    // Act
    let moved = run(
        &fixture,
        &relocate(&fixture, &["a.txt"], &["Rangé", "b.txt"]),
    );

    // Assert
    assert_eq!(moved, Ok(()));
    assert_eq!(content(&fixture, "Documents/a.txt"), None);
    let there = content(&fixture, "Documents/Rangé/b.txt");
    assert_eq!(there.as_deref(), Some("a"));
}

#[test]
fn should_rename_when_only_case_changes() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/note.txt", "a");

    // Act
    let moved = run(&fixture, &relocate(&fixture, &["note.txt"], &["Note.txt"]));

    // Assert
    assert_eq!(moved, Ok(()));
    assert_eq!(fixture.names(&[]), ["Note.txt"]);
}

#[test]
fn should_refuse_move_when_it_would_overwrite_or_change_type() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/a.txt", "a");
    fixture.write("Documents/b.txt", "b");

    // Act
    let refused = [["b.txt"], ["a.bat"], ["a.txt"]]
        .map(|to| refusal(&fixture, &relocate(&fixture, &["a.txt"], &to)));

    // Assert
    let expected = [FileError::Exists, FileError::NotWritable, FileError::Exists];
    assert_eq!(refused, expected.map(Some));
}

#[test]
fn should_refuse_move_when_destination_is_impossible() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/a/b.txt", "b");

    // Act
    let refused = [
        refusal(&fixture, &relocate(&fixture, &["a"], &["a", "c"])),
        refusal(&fixture, &relocate(&fixture, &[], &["c"])),
        refusal(&fixture, &relocate(&fixture, &["a"], &["absent", "c"])),
    ];

    // Assert
    let expected = [
        FileError::Destination,
        FileError::Destination,
        FileError::NotFound,
    ];
    assert_eq!(refused, expected.map(Some));
}

#[test]
fn should_refuse_every_change_when_file_announces_a_secret() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/mots de passe.txt", "1234");
    let secret = ["mots de passe.txt"];

    // Act
    let refused = [
        refusal(&fixture, &relocate(&fixture, &secret, &["liste.txt"])),
        refusal(&fixture, &edit(&fixture, &secret, "", "x")),
        refusal(&fixture, &FileChange::Trash(fixture.place(&secret))),
        refusal(&fixture, &create(&fixture, &["mdp.txt"], "x")),
    ];

    // Assert
    assert_eq!(refused, [Some(FileError::Secret); 4]);
}

#[test]
fn should_change_only_the_passage_when_file_is_edited() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/courses.txt", "pain complet\r\nlait\r\n");

    // Act
    let edited = run(
        &fixture,
        &edit(&fixture, &["courses.txt"], "pain complet", "riz"),
    );

    // Assert
    assert_eq!(edited, Ok(()));
    let after = content(&fixture, "Documents/courses.txt");
    assert_eq!(after.as_deref(), Some("riz\r\nlait\r\n"));
}

#[test]
fn should_keep_file_when_its_content_changed_after_check() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/a.txt", "un deux");
    let change = edit(&fixture, &["a.txt"], "un", "trois");
    let shown = checked(&fixture, &change);
    fixture.write("Documents/a.txt", "un quatre");

    // Act
    let edited = fixture.apply(&change, &shown, &CancellationToken::new());

    // Assert
    assert_eq!(edited, Err(FileError::Changed));
    let after = content(&fixture, "Documents/a.txt");
    assert_eq!(after.as_deref(), Some("un quatre"));
}

#[test]
fn should_refuse_reading_and_editing_when_file_has_another_name() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("ailleurs/prive.txt", "privé");
    fs::hard_link(
        fixture.path("ailleurs/prive.txt"),
        fixture.path("Documents/lien.txt"),
    )
    .expect("lien créé");

    // Act
    let read = fixture.read(&["lien.txt"]);
    let edited = refusal(&fixture, &edit(&fixture, &["lien.txt"], "", "x"));

    // Assert
    assert_eq!(read, Err(FileError::Linked));
    assert_eq!(edited, Some(FileError::Linked));
}

#[test]
fn should_refuse_when_folder_becomes_a_junction_after_check() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/Factures/autre.txt", "a");
    let change = create(&fixture, &["Factures", "edf.txt"], "x");
    let shown = checked(&fixture, &change);
    fs::rename(
        fixture.path("Documents/Factures"),
        fixture.path("Documents/Anciennes"),
    )
    .expect("dossier renommé");
    fixture.junction(r"Documents\Factures", "ailleurs");

    // Act
    let created = fixture.apply(&change, &shown, &CancellationToken::new());

    // Assert
    assert_eq!(created, Err(FileError::NotFound));
    assert_eq!(content(&fixture, "ailleurs/edf.txt"), None);
}

#[test]
fn should_change_nothing_when_cancelled() {
    // Arrange
    let fixture = Fixture::new();
    let change = create(&fixture, &["a.txt"], "x");
    let shown = checked(&fixture, &change);
    let cancel = CancellationToken::new();
    cancel.cancel();

    // Act
    let created = fixture.apply(&change, &shown, &cancel);

    // Assert
    assert_eq!(created, Err(FileError::Cancelled));
    assert_eq!(fixture.names(&[]), Vec::<String>::new());
}

#[test]
fn should_recycle_folder_with_its_content_when_asked() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/Vieux/a.txt", "a");

    // Act
    let trashed = run(&fixture, &FileChange::Trash(fixture.place(&["Vieux"])));

    // Assert
    assert_eq!(trashed, Ok(()));
    assert_eq!(content(&fixture, "corbeille/a.txt").as_deref(), Some("a"));
}

#[test]
fn should_refuse_to_recycle_when_place_is_the_allowed_folder() {
    // Arrange
    let fixture = Fixture::new();

    // Act
    let refused = refusal(&fixture, &FileChange::Trash(fixture.place(&[])));

    // Assert
    assert_eq!(refused, Some(FileError::Destination));
}

#[test]
fn should_say_file_is_busy_when_another_program_writes_it() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/a.txt", "a");
    let change = edit(&fixture, &["a.txt"], "a", "b");
    let shown = checked(&fixture, &change);
    let _writer = fs::OpenOptions::new()
        .append(true)
        .open(fixture.path("Documents/a.txt"))
        .expect("fichier ouvert");

    // Act
    let edited = fixture.apply(&change, &shown, &CancellationToken::new());

    // Assert
    assert_eq!(edited, Err(FileError::Busy));
}

fn checked(fixture: &Fixture, change: &FileChange) -> CheckedChange {
    let checked = fixture.check(change);
    checked.unwrap_or_else(|error| panic!("changement vérifié : {error}"))
}

#[test]
fn should_refuse_folder_when_it_holds_a_secret_at_any_depth() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/Perso/a/mots de passe.txt", "1234");
    fixture.write("Documents/Projet/.env", "CLE=1");
    fixture.write("Documents/Coffre/base.kdbx", "x");

    // Act
    let refused = ["Perso", "Projet", "Coffre"].map(|name| {
        [
            refusal(&fixture, &FileChange::Trash(fixture.place(&[name]))),
            refusal(&fixture, &relocate(&fixture, &[name], &["Ailleurs"])),
        ]
    });

    // Assert
    assert_eq!(refused, [[Some(FileError::HoldsSecret); 2]; 3]);
}

#[test]
fn should_keep_file_when_another_took_its_place_after_check() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/rapport.docx", "v1");
    let change = FileChange::Trash(fixture.place(&["rapport.docx"]));
    let shown = checked(&fixture, &change);
    fixture.write("Documents/rapport.docx", "version 2");

    // Act
    let trashed = fixture.apply(&change, &shown, &CancellationToken::new());

    // Assert
    assert_eq!(trashed, Err(FileError::Changed));
}

#[test]
fn should_refuse_name_when_a_development_tool_would_run_it() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/a.json", "{}");

    // Act
    let refused = [
        refusal(&fixture, &create(&fixture, &["Package.json"], "{}")),
        refusal(
            &fixture,
            &relocate(&fixture, &["a.json"], &["package.json"]),
        ),
    ];

    // Assert
    assert_eq!(refused, [Some(FileError::NotWritable); 2]);
}

#[test]
fn should_say_access_is_denied_when_file_is_read_only() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/a.txt", "a");
    let path = fixture.path("Documents/a.txt");
    let mut permissions = fs::metadata(&path).expect("fichier lu").permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).expect("lecture seule posée");

    // Act
    let edited = run(&fixture, &edit(&fixture, &["a.txt"], "a", "b"));

    // Assert
    assert_eq!(edited, Err(FileError::Denied));
}

#[test]
fn should_refuse_edit_when_file_would_become_too_large() {
    // Arrange
    let fixture = Fixture::new();
    let limit = usize::try_from(super::MAX_FILE_BYTES).expect("taille");
    fixture.write("Documents/a.txt", &"a".repeat(limit));

    // Act
    let refused = refusal(&fixture, &edit(&fixture, &["a.txt"], "", "b"));

    // Assert
    assert_eq!(refused, Some(FileError::TooLarge));
}
