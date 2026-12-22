//! Tests de la lecture, sur un vrai dossier.

use std::fs;

use super::bench::{Fixture, RealDisk, TestDisk, TestReader};
use super::*;

fn found_names(found: &FoundFiles) -> Vec<String> {
    let mut names: Vec<String> = found
        .places
        .iter()
        .map(|found| found.place.inside.join("/"))
        .collect();
    names.sort();
    names
}

#[test]
fn should_read_text_when_file_is_in_allowed_folder() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/maison/courses.txt", "Thé, café");

    // Act
    let text = fixture.read(&["maison", "courses.txt"]);

    // Assert
    assert_eq!(text, Ok("Thé, café".to_owned()));
}

#[test]
fn should_refuse_file_when_path_climbs_out() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("ailleurs/prive.txt", "privé");

    // Act
    let climbed = fixture.read(&["..", "ailleurs", "prive.txt"]);
    let joined = fixture.read(&[r"..\ailleurs\prive.txt"]);
    let absolute = fixture.read(&[r"C:\Windows\win.ini"]);

    // Assert
    assert_eq!(
        [climbed, joined, absolute],
        [const { Err(FileError::NotFound) }; 3]
    );
}

#[test]
fn should_refuse_file_when_junction_leads_outside() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("ailleurs/prive.txt", "privé");
    fixture.junction(r"Documents\lien", "ailleurs");

    // Act
    let text = fixture.read(&["lien", "prive.txt"]);

    // Assert
    assert_eq!(text, Err(FileError::NotFound));
}

#[test]
fn should_refuse_file_when_junction_stays_inside() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/reel/a.txt", "a");
    fixture.junction(r"Documents\lien", r"Documents\reel");

    // Act
    let text = fixture.read(&["lien", "a.txt"]);

    // Assert
    assert_eq!(text, Err(FileError::NotFound));
}

#[test]
fn should_read_file_when_case_differs() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/Été/Liste.txt", "a");

    // Act
    let text = fixture.read(&["ÉTÉ", "liste.TXT"]);

    // Assert
    assert_eq!(text, Ok("a".to_owned()));
}

#[test]
fn should_refuse_everything_when_folder_became_a_junction() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("ailleurs/prive.txt", "privé");
    fs::remove_dir(fixture.dir.path().join("Documents")).expect("dossier retiré");
    fixture.junction("Documents", "ailleurs");

    // Act
    let text = fixture.read(&["prive.txt"]);

    // Assert
    assert_eq!(text, Err(FileError::NotFound));
}

#[test]
fn should_refuse_file_when_inside_configuration_or_app_data() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/.ssh/config.txt", "clé");
    fixture.write("Documents/sauvegarde/AppData/session.txt", "session");

    // Act
    let configuration = fixture.read(&[".ssh", "config.txt"]);
    let app_data = fixture.read(&["sauvegarde", "AppData", "session.txt"]);

    // Assert
    assert_eq!(
        [configuration, app_data],
        [const { Err(FileError::NotFound) }; 2]
    );
}

#[test]
fn should_refuse_file_when_system_protects_its_folder() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/nexus/profil.txt", "données");
    let nexus = fixture.dir.path().join("Documents").join("nexus");
    let disk = RealDisk {
        protected: vec![fs::canonicalize(nexus).expect("chemin réel")],
    };

    // Act
    let text = file_library(Arc::new(disk), Arc::new(TestDisk), Arc::new(TestReader)).read(
        &fixture.place(&["nexus", "profil.txt"]),
        &CancellationToken::new(),
    );

    // Assert
    assert_eq!(text, Err(FileError::NotFound));
}

#[test]
fn should_refuse_file_when_name_announces_passwords() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/Mots de passe.csv", "banque;1234");

    // Act
    let text = fixture.read(&["Mots de passe.csv"]);

    // Assert
    assert_eq!(text, Err(FileError::Secret));
}

#[test]
fn should_refuse_file_when_larger_than_limit() {
    // Arrange
    let fixture = Fixture::new();
    let size = usize::try_from(MAX_FILE_BYTES + 1).expect("taille");
    fixture.write("Documents/enorme.txt", &"a".repeat(size));

    // Act
    let text = fixture.read(&["enorme.txt"]);

    // Assert
    assert_eq!(text, Err(FileError::TooLarge));
}

#[test]
fn should_report_missing_file_when_name_unknown() {
    // Arrange
    let fixture = Fixture::new();

    // Act
    let text = fixture.read(&["absent.txt"]);

    // Assert
    assert_eq!(text, Err(FileError::NotFound));
}

#[test]
fn should_refuse_reading_when_place_is_a_folder_named_like_a_text() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/notes.txt/a.txt", "a");

    // Act
    let text = fixture.read(&["notes.txt"]);

    // Assert
    assert_eq!(text, Err(FileError::NotText));
}

#[test]
fn should_list_folders_first_then_names_when_listing() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/zoo.txt", "z");
    fixture.write("Documents/Été.txt", "e");
    fixture.write("Documents/photos/a.txt", "a");

    // Act
    let names = fixture.names(&[]);

    // Assert
    assert_eq!(names, ["photos", "Été.txt", "zoo.txt"]);
}

#[test]
fn should_leave_out_links_and_configuration_when_listing() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/visible.txt", "v");
    fixture.write("Documents/.env", "CLE=1");
    fixture.junction(r"Documents\lien", "ailleurs");

    // Act
    let names = fixture.names(&[]);

    // Assert
    assert_eq!(names, ["visible.txt"]);
}

#[test]
fn should_leave_out_hidden_files_when_listing() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/desktop.ini", "[a]");
    fixture.hide("desktop.ini");

    // Act
    let names = fixture.names(&[]);

    // Assert
    assert!(names.is_empty());
}

#[test]
fn should_refuse_file_when_its_folder_is_hidden() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/prive/journal.txt", "a");
    fixture.hide("prive");

    // Act
    let text = fixture.read(&["prive", "journal.txt"]);

    // Assert
    assert_eq!(text, Err(FileError::NotFound));
}

#[test]
fn should_find_nothing_when_name_is_a_device() {
    // Arrange
    let fixture = Fixture::new();

    // Act
    let text = fixture.read(&["NUL.txt"]);

    // Assert
    assert_eq!(text, Err(FileError::NotFound));
}

#[test]
fn should_say_list_is_partial_when_cancelled() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/a.txt", "a");
    let cancel = CancellationToken::new();
    cancel.cancel();

    // Act
    let content = Fixture::library().list(&fixture.place(&[]), &cancel);

    // Assert
    assert!(content.is_ok_and(|content| !content.is_complete));
}

#[test]
fn should_describe_file_when_listing() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/scan.pdf", "12345");

    // Act
    let entries = Fixture::library().list(&fixture.place(&[]), &CancellationToken::new());

    // Assert
    let entry = entries.map(|mut content| content.entries.remove(0));
    assert!(entry.is_ok_and(|entry| {
        entry.size == 5 && entry.modified.is_some() && entry.is_readable && !entry.is_folder
    }));
}

#[test]
fn should_mark_file_unreadable_when_listing_an_image() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/photo.jpg", "12345");

    // Act
    let entries = Fixture::library().list(&fixture.place(&[]), &CancellationToken::new());

    // Assert
    assert!(entries.is_ok_and(|content| content.entries.iter().all(|entry| !entry.is_readable)));
}

#[test]
fn should_find_file_in_subfolder_when_every_word_matches() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/2026/EDF_Facturé_mars.txt", "f");
    fixture.write("Documents/2026/facture eau.txt", "f");

    // Act
    let found = fixture.search(&["facture", "edf"]);

    // Assert
    assert_eq!(found_names(&found), ["2026/EDF_Facturé_mars.txt"]);
    assert!(found.is_complete);
}

#[test]
fn should_not_follow_junction_when_searching() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("ailleurs/facture.txt", "f");
    fixture.junction(r"Documents\lien", "ailleurs");

    // Act
    let found = fixture.search(&["facture"]);

    // Assert
    assert!(found.places.is_empty());
}

#[test]
fn should_stop_when_enough_files_found() {
    // Arrange
    let fixture = Fixture::new();
    for number in 0..60 {
        fixture.write(&format!("Documents/facture {number}.txt"), "f");
    }
    fixture.write("Documents/sous-dossier/facture.txt", "f");

    // Act
    let found = fixture.search(&["facture"]);

    // Assert
    assert_eq!((found.places.len(), found.is_complete), (51, false));
}

#[test]
fn should_find_nothing_when_search_cancelled() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/facture.txt", "f");
    let cancel = CancellationToken::new();
    cancel.cancel();

    // Act
    let found = fixture.search_until(&["facture"], &cancel);

    // Assert
    assert!(found.places.is_empty() && !found.is_complete);
}

#[test]
fn should_say_search_is_partial_when_folder_is_missing() {
    // Arrange
    let fixture = Fixture::new();
    fs::remove_dir(fixture.dir.path().join("Documents")).expect("dossier retiré");

    // Act
    let found = fixture.search(&["facture"]);

    // Assert
    assert!(found.places.is_empty() && !found.is_complete);
}

#[test]
fn should_give_document_to_its_reader_when_file_is_pdf_or_word() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/facture.pdf", "87\u{200B} €\r\n");
    fixture.write("Documents/lettre.DOCX", "Bonjour");

    // Act
    let texts = ["facture.pdf", "lettre.DOCX"].map(|name| fixture.read(&[name]));

    // Assert
    let expected = ["pdf : 87 €\n", "word : Bonjour"];
    assert_eq!(texts, expected.map(|text| Ok(text.to_owned())));
}

#[test]
fn should_read_document_when_larger_than_text_limit() {
    // Arrange
    let fixture = Fixture::new();
    let size = usize::try_from(MAX_FILE_BYTES + 1).expect("taille");
    fixture.write("Documents/scan.pdf", &"a".repeat(size));

    // Act
    let text = fixture.read(&["scan.pdf"]);

    // Assert
    assert!(text.is_ok());
}

#[test]
fn should_refuse_document_when_larger_than_its_limit() {
    // Arrange
    let fixture = Fixture::new();
    let size = usize::try_from(MAX_DOCUMENT_BYTES + 1).expect("taille");
    fixture.write("Documents/enorme.pdf", &"a".repeat(size));

    // Act
    let text = fixture.read(&["enorme.pdf"]);

    // Assert
    assert_eq!(text, Err(FileError::TooLarge));
}

#[test]
fn should_refuse_document_when_name_announces_passwords() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/Mots de passe.pdf", "1234");

    // Act
    let text = fixture.read(&["Mots de passe.pdf"]);

    // Assert
    assert_eq!(text, Err(FileError::Secret));
}

#[test]
fn should_stop_reading_document_when_cancelled() {
    // Arrange
    let fixture = Fixture::new();
    fixture.write("Documents/facture.pdf", "87 €");
    let cancel = CancellationToken::new();
    cancel.cancel();

    // Act
    let text = fixture.read_until(&["facture.pdf"], &cancel);

    // Assert
    assert_eq!(text, Err(FileError::Cancelled));
}
