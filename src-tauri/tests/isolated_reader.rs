//! Lecture d'un document par le vrai programme de NEXUS, lancé à part.

use std::io::{Cursor, Write as _};
use std::path::PathBuf;

use nexus_lib::IsolatedReader;
use nexus_session::{CancellationToken, DocumentKind, DocumentReader, FileError};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

fn read(kind: DocumentKind, document: &[u8]) -> Result<String, FileError> {
    IsolatedReader::new(PathBuf::from(env!("CARGO_BIN_EXE_nexus"))).text(
        kind,
        document.to_vec(),
        &CancellationToken::new(),
    )
}

/// PDF d'une page ; la bibliothèque retrouve seule les objets d'un fichier sans table.
fn pdf(content: &str) -> Vec<u8> {
    format!(
        "%PDF-1.7\n1 0 obj\n<</Type/Catalog/Pages 2 0 R>>\nendobj\n\
         2 0 obj\n<</Type/Pages/Kids[3 0 R]/Count 1>>\nendobj\n\
         3 0 obj\n<</Type/Page/Parent 2 0 R/MediaBox[0 0 600 800]/Contents 4 0 R\
         /Resources<</Font<</F 5 0 R>>>>>>\nendobj\n\
         4 0 obj\n<</Length {}>>stream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>\nendobj\n\
         trailer\n<</Size 6/Root 1 0 R>>\n%%EOF",
        content.len()
    )
    .into_bytes()
}

#[test]
fn should_give_text_when_document_is_readable() {
    // Arrange
    let document = pdf("BT /F 12 Tf 50 700 Td (Facture de mai) Tj ET");

    // Act
    let text = read(DocumentKind::Pdf, &document);

    // Assert
    assert_eq!(text.as_deref(), Ok("[Page 1]\nFacture de mai\n"));
}

#[test]
fn should_report_no_text_when_pages_are_images() {
    // Act
    let text = read(DocumentKind::Pdf, &pdf("0 0 100 100 re f"));

    // Assert
    assert_eq!(text, Err(FileError::NoText));
}

#[test]
fn should_report_unreadable_when_document_is_damaged() {
    // Act
    let text = read(DocumentKind::Word, b"pas un document");

    // Assert
    assert_eq!(text, Err(FileError::Unreadable));
}

#[test]
fn should_give_text_when_document_is_word() {
    // Arrange
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    archive
        .start_file("word/document.xml", SimpleFileOptions::default())
        .expect("partie ouverte");
    archive
        .write_all("<w:p><w:r><w:t>Été</w:t></w:r></w:p>".as_bytes())
        .expect("partie écrite");
    let document = archive.finish().expect("archive finie").into_inner();

    // Act
    let text = read(DocumentKind::Word, &document);

    // Assert
    assert_eq!(text.as_deref(), Ok("Été"));
}

#[test]
fn should_report_protection_when_office_encrypted_the_document() {
    // Act
    let text = read(DocumentKind::Word, b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1");

    // Assert
    assert_eq!(text, Err(FileError::Protected));
}

#[test]
fn should_stop_reader_when_reading_is_cancelled() {
    // Arrange
    let reader = IsolatedReader::new(PathBuf::from(env!("CARGO_BIN_EXE_nexus")));
    let cancel = CancellationToken::new();
    cancel.cancel();

    // Act
    let text = reader.text(DocumentKind::Pdf, vec![0; 1024], &cancel);

    // Assert
    assert_eq!(text, Err(FileError::Cancelled));
}
