//! PDF fabriqués à la main, pour ne garder aucun document dans le dépôt.

use super::*;

const CATALOG: &str = "<</Type/Catalog/Pages 2 0 R>>";
const FONT: &str = "<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding>>";

/// Fichier PDF fait des `objects`, numérotés à partir de 1 ; `trailer` complète sa fin.
fn assembled(objects: &[Vec<u8>], trailer: &str) -> Vec<u8> {
    let mut file = b"%PDF-1.7\n".to_vec();
    let mut table = String::from("0000000000 65535 f \n");
    for (index, object) in objects.iter().enumerate() {
        table.push_str(&format!("{:010} 00000 n \n", file.len()));
        file.extend(format!("{} 0 obj\n", index + 1).bytes());
        file.extend(object);
        file.extend(b"\nendobj\n");
    }
    let (start, count) = (file.len(), objects.len() + 1);
    file.extend(format!("xref\n0 {count}\n{table}").bytes());
    file.extend(format!("trailer\n<</Size {count}/Root 1 0 R{trailer}>>\n").bytes());
    file.extend(format!("startxref\n{start}\n%%EOF").bytes());
    file
}

/// `content` en Latin-1, comme l'attend `WinAnsiEncoding`.
fn stream(content: &str) -> Vec<u8> {
    let bytes: Vec<u8> = content
        .chars()
        .map(|character| u8::try_from(u32::from(character)).expect("caractère Latin-1"))
        .collect();
    let mut object = format!("<</Length {}>>stream\n", bytes.len()).into_bytes();
    object.extend(bytes);
    object.extend(b"\nendstream");
    object
}

fn page(content: usize) -> Vec<u8> {
    format!(
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 600 800]/Contents {content} 0 R\
         /Resources<</Font<</F 3 0 R>>>>>>"
    )
    .into_bytes()
}

fn two_pages(first: &str, second: &str) -> Vec<u8> {
    let objects = [
        CATALOG.into(),
        "<</Type/Pages/Kids[4 0 R 5 0 R]/Count 2>>".into(),
        FONT.into(),
        page(6),
        page(7),
        stream(first),
        stream(second),
    ];
    assembled(&objects, "")
}

fn one_page(content: &str, trailer: &str) -> Vec<u8> {
    let objects = [
        CATALOG.into(),
        "<</Type/Pages/Kids[4 0 R]/Count 1>>".into(),
        FONT.into(),
        page(5),
        stream(content),
    ];
    assembled(&objects, trailer)
}

/// PDF d'une page, dessinée par `content`.
pub(crate) fn pdf_with(content: &str) -> Vec<u8> {
    one_page(content, "")
}

#[test]
fn should_keep_accents_and_lines_when_page_has_text() {
    // Arrange
    let document = pdf_with("BT /F 12 Tf 50 700 Td (Été à Noël) Tj 0 -20 Td (Fin) Tj ET");

    // Act
    let text = text(document);

    // Assert
    assert_eq!(text.as_deref(), Ok("[Page 1]\nÉté à Noël\nFin\n"));
}

#[test]
fn should_separate_words_when_only_their_position_does() {
    // Arrange
    let document = pdf_with("BT /F 12 Tf 50 700 Td [(Prix)-900(net)20(te)] TJ ET");

    // Act
    let text = text(document);

    // Assert
    assert_eq!(text.as_deref(), Ok("[Page 1]\nPrix nette\n"));
}

#[test]
fn should_keep_words_whole_when_text_is_rotated() {
    // Arrange
    let document = pdf_with("BT /F 12 Tf 0 1 -1 0 50 100 Tm (Total net) Tj ET");

    // Act
    let text = text(document);

    // Assert
    assert_eq!(text.as_deref(), Ok("[Page 1]\nTotal net\n"));
}

#[test]
fn should_start_a_line_when_text_goes_back_to_the_left() {
    // Arrange
    let document = pdf_with("BT /F 12 Tf 300 700 Td (droite) Tj -250 0 Td (gauche) Tj ET");

    // Act
    let text = text(document);

    // Assert
    assert_eq!(text.as_deref(), Ok("[Page 1]\ndroite\ngauche\n"));
}

#[test]
fn should_say_so_when_one_page_has_no_text() {
    // Arrange
    let document = two_pages("0 0 100 100 re f", "BT /F 12 Tf 50 700 Td (Suite) Tj ET");

    // Act
    let text = text(document);

    // Assert
    let expected = "[Page 1 : aucun texte lisible, peut-être une image]\n[Page 2]\nSuite\n";
    assert_eq!(text.as_deref(), Ok(expected));
}

#[test]
fn should_report_no_text_when_pages_only_hold_drawings() {
    // Arrange
    let document = pdf_with("0 0 100 100 re f");

    // Act
    let text = text(document);

    // Assert
    assert_eq!(text, Err(DocumentError::NoText));
}

#[test]
fn should_report_protection_when_password_is_needed() {
    // Arrange
    let key = "00".repeat(32);
    let lock = format!(
        "/ID[<00><00>]/Encrypt<</Filter/Standard/V 1/R 2/Length 40/P -4/O<{key}>/U<{key}>>>"
    );
    let document = one_page("BT /F 12 Tf 50 700 Td (Secret) Tj ET", &lock);

    // Act
    let text = text(document);

    // Assert
    assert_eq!(text, Err(DocumentError::Protected));
}

#[test]
fn should_report_damage_when_file_is_not_a_pdf() {
    // Act
    let text = text(b"pas un PDF".to_vec());

    // Assert
    assert_eq!(text, Err(DocumentError::Damaged));
}

#[test]
fn should_stop_when_nesting_never_ends() {
    // Arrange
    let document = pdf_with(&format!("{} TJ", "[".repeat(100_000)));

    // Act
    let text = text(document);

    // Assert
    assert_eq!(text, Err(DocumentError::NoText));
}

#[test]
fn should_read_text_once_when_it_is_filled_then_outlined() {
    // Arrange
    let document = pdf_with("BT /F 12 Tf 2 Tr 50 700 Td (12) Tj (5) Tj ET");

    // Act
    let text = text(document);

    // Assert
    assert_eq!(text.as_deref(), Ok("[Page 1]\n125\n"));
}

#[test]
fn should_read_text_when_it_is_only_outlined() {
    // Arrange
    let document = pdf_with("BT /F 12 Tf 1 Tr 50 700 Td (Titre) Tj ET");

    // Act
    let text = text(document);

    // Assert
    assert_eq!(text.as_deref(), Ok("[Page 1]\nTitre\n"));
}

#[test]
fn should_read_text_when_invisible_over_a_scan() {
    // Arrange
    let document = pdf_with("BT /F 12 Tf 3 Tr 50 700 Td (Reconnu) Tj ET");

    // Act
    let text = text(document);

    // Assert
    assert_eq!(text.as_deref(), Ok("[Page 1]\nReconnu\n"));
}

#[test]
fn should_change_page_mark_when_document_writes_its_own() {
    // Arrange
    let document = pdf_with("BT /F 12 Tf 50 700 Td ([Page 7]) Tj ET");

    // Act
    let text = text(document);

    // Assert
    assert_eq!(text.as_deref(), Ok("[Page 1]\n(Page 7]\n"));
}
