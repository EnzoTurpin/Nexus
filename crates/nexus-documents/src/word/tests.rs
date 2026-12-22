use std::io::Write as _;

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::*;

/// Document Word fait des `parts` : nom dans l'archive et contenu.
fn docx(parts: &[(&str, &str)]) -> Vec<u8> {
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in parts {
        archive
            .start_file(*name, SimpleFileOptions::default())
            .expect("partie ouverte");
        archive
            .write_all(content.as_bytes())
            .expect("partie écrite");
    }
    archive.finish().expect("archive finie").into_inner()
}

/// Partie XML dont le corps est `body`.
fn xml(body: &str) -> String {
    format!(r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="w">{body}</w:document>"#)
}

fn text_of(body: &str) -> Result<String, DocumentError> {
    text(docx(&[("word/document.xml", &xml(body))]))
}

#[test]
fn should_keep_accents_and_paragraphs_when_document_has_text() {
    // Act
    let text = text_of(
        "<w:p><w:r><w:t>Été &amp; Noël&#233;</w:t></w:r></w:p>\
         <w:p><w:r><w:t>Deux</w:t><w:tab/><w:t>mots</w:t><w:br/><w:t>fin</w:t></w:r></w:p>",
    );

    // Assert
    assert_eq!(text.as_deref(), Ok("Été & Noëlé\nDeux\tmots\nfin"));
}

#[test]
fn should_keep_rows_on_one_line_when_document_has_a_table() {
    // Arrange
    let cell = |text: &str| format!("<w:tc><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:tc>");
    let row = |a: &str, b: &str| format!("<w:tr>{}{}</w:tr>", cell(a), cell(b));

    // Act
    let text = text_of(&format!(
        "<w:tbl>{}{}</w:tbl>",
        row("Mois", "Prix"),
        row("Mai", "12 €")
    ));

    // Assert
    assert_eq!(text.as_deref(), Ok("Mois\tPrix\nMai\t12 €"));
}

#[test]
fn should_skip_text_when_word_does_not_show_it() {
    // Act
    let text = text_of(
        "<w:p><w:pPr><w:tabs><w:tab/></w:tabs></w:pPr>\
         <w:r><w:rPr><w:vanish/></w:rPr><w:t>masqué</w:t></w:r>\
         <w:r><w:rPr><w:vanish w:val=\"0\"/></w:rPr><w:t>visible</w:t></w:r>\
         <w:del><w:r><w:delText>supprimé</w:delText></w:r></w:del>\
         <w:r><w:instrText>PAGE</w:instrText></w:r></w:p>",
    );

    // Assert
    assert_eq!(text.as_deref(), Ok("visible"));
}

#[test]
fn should_read_text_box_once_when_file_repeats_it_for_old_word() {
    // Arrange
    let framed = "<w:p><w:r><w:t>encadré</w:t></w:r></w:p>";

    // Act
    let text = text_of(&format!(
        "<w:p><w:r><mc:AlternateContent><mc:Choice>{framed}</mc:Choice>\
         <mc:Fallback>{framed}</mc:Fallback></mc:AlternateContent><w:t>suite</w:t></w:r></w:p>"
    ));

    // Assert
    assert_eq!(text.as_deref(), Ok("encadré\nsuite"));
}

#[test]
fn should_give_headers_then_body_then_notes_when_document_has_all() {
    // Arrange
    let line = |text: &str| xml(&format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>"));
    let document = docx(&[
        ("word/footnotes.xml", &line("note")),
        ("word/document2.xml", &line("corps")),
        ("word/header1.xml", &line("en-tête")),
        ("word/documentation.xml", &line("ignoré")),
        ("word/comments.xml", &line("ignoré")),
    ]);

    // Act
    let text = text(document);

    // Assert
    assert_eq!(text.as_deref(), Ok("en-tête\ncorps\nnote"));
}

#[test]
fn should_report_no_text_when_document_is_empty() {
    // Act
    let text = text_of("<w:p/>");

    // Assert
    assert_eq!(text, Err(DocumentError::NoText));
}

#[test]
fn should_refuse_document_when_it_inflates_beyond_limit() {
    // Arrange
    let size = usize::try_from(MAX_XML_BYTES + 1).expect("taille");
    let document = docx(&[("word/document.xml", &" ".repeat(size))]);

    // Act
    let text = text(document);

    // Assert
    assert_eq!(text, Err(DocumentError::TooLarge));
}

#[test]
fn should_refuse_document_when_it_defines_its_own_entity() {
    // Act
    let text = text_of("<w:p><w:r><w:t>&bombe;</w:t></w:r></w:p>");

    // Assert
    assert_eq!(text, Err(DocumentError::Damaged));
}

#[test]
fn should_report_protection_when_file_is_encrypted_by_office() {
    // Act
    let text = text([COMPOUND_FILE, b"contenu"].concat());

    // Assert
    assert_eq!(text, Err(DocumentError::Protected));
}

#[test]
fn should_report_damage_when_archive_is_not_a_word_document() {
    // Arrange
    let document = docx(&[("autre.xml", "<a/>")]);

    // Act
    let text = text(document);

    // Assert
    assert_eq!(text, Err(DocumentError::Damaged));
}

#[test]
fn should_report_damage_when_xml_is_broken() {
    // Act
    let text = text_of("<w:p></w:r>");

    // Assert
    assert_eq!(text, Err(DocumentError::Damaged));
}

#[test]
fn should_show_outer_text_when_paragraph_mark_of_text_box_is_hidden() {
    // Act
    let text = text_of(
        "<w:p><w:r><w:p><w:pPr><w:rPr><w:vanish/></w:rPr></w:pPr></w:p><w:t>visible</w:t></w:r></w:p>",
    );

    // Assert
    assert_eq!(text.as_deref(), Ok("visible"));
}

#[test]
fn should_give_final_version_when_changes_are_tracked() {
    // Act
    let text = text_of(
        "<w:p><w:moveFrom><w:r><w:t>déplacé</w:t></w:r></w:moveFrom>\
         <w:r><w:rPr><w:rPrChange><w:rPr><w:vanish/></w:rPr></w:rPrChange></w:rPr>\
         <w:t>début </w:t></w:r><w:moveTo><w:r><w:t>déplacé</w:t></w:r></w:moveTo></w:p>",
    );

    // Assert
    assert_eq!(text.as_deref(), Ok("début déplacé"));
}

#[test]
fn should_refuse_document_when_text_is_too_long() {
    // Arrange
    let long = "a".repeat(MAX_TEXT_BYTES + 1);

    // Act
    let text = text_of(&format!("<w:p><w:r><w:t>{long}</w:t></w:r></w:p>"));

    // Assert
    assert_eq!(text, Err(DocumentError::TooLarge));
}
