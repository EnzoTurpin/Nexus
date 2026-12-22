//! Décodage d'un fichier texte : UTF-8, UTF-16 avec marque d'ordre, sinon l'ancien encodage de
//! Windows, encore utilisé par Excel pour ses CSV.

use nexus_agent::confirmation::{is_hidden_character, is_variation_selector};

/// Au-delà d'un caractère de commande sur 20, ce n'est pas du texte.
const CONTROL_RATIO: usize = 20;

/// Caractères de Windows-1252 entre 0x80 et 0x9F ; le reste suit Latin-1.
const WINDOWS_1252: [char; 32] = [
    '€', '\u{FFFD}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{FFFD}', 'Ž',
    '\u{FFFD}', '\u{FFFD}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{FFFD}',
    'ž', 'Ÿ',
];

/// Façon dont un fichier texte est écrit.
#[derive(Clone, Copy)]
pub(super) enum Encoding {
    Utf8,
    /// UTF-8 précédé d'une marque d'ordre.
    Utf8Marked,
    Utf16Little,
    Utf16Big,
    Windows1252,
}

/// Texte de `bytes`, ou rien si ce n'en est pas. Les caractères invisibles sont retirés : ils
/// permettraient de donner à Claude un texte que l'utilisateur ne voit pas.
pub(super) fn decoded(bytes: &[u8]) -> Option<String> {
    raw(bytes).map(|(_encoding, text)| cleaned(&text))
}

/// Encodage et texte de `bytes` tel qu'il est écrit, ou rien si ce n'en est pas.
pub(super) fn raw(bytes: &[u8]) -> Option<(Encoding, String)> {
    let (encoding, text) = match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => (
            Encoding::Utf8Marked,
            String::from_utf8_lossy(rest).into_owned(),
        ),
        [0xFF, 0xFE, rest @ ..] => (Encoding::Utf16Little, utf16(rest, u16::from_le_bytes)),
        [0xFE, 0xFF, rest @ ..] => (Encoding::Utf16Big, utf16(rest, u16::from_be_bytes)),
        _ => match std::str::from_utf8(bytes) {
            Ok(text) => (Encoding::Utf8, text.to_owned()),
            Err(_not_utf8) => (
                Encoding::Windows1252,
                bytes.iter().copied().map(windows_1252).collect(),
            ),
        },
    };
    is_text(&text).then_some((encoding, text))
}

fn utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let units = bytes.as_chunks::<2>().0.iter().copied().map(unit);
    char::decode_utf16(units)
        .map(|decoded| decoded.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

fn windows_1252(byte: u8) -> char {
    match byte {
        0x80..=0x9F => WINDOWS_1252[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}

/// Octet de `character` en Windows-1252, s'il y existe.
pub(super) fn windows_1252_byte(character: char) -> Option<u8> {
    if character == char::REPLACEMENT_CHARACTER {
        return None;
    }
    (0..=u8::MAX).find(|&byte| windows_1252(byte) == character)
}

fn is_text(text: &str) -> bool {
    let controls = text.chars().filter(|&character| is_command(character));
    !text.contains('\0') && controls.count() * CONTROL_RATIO <= text.chars().count()
}

fn is_command(character: char) -> bool {
    character.is_control() && !matches!(character, '\n' | '\r' | '\t')
}

/// `text` sans caractère invisible ni de commande, aux fins de ligne simples.
pub(super) fn cleaned(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|&character| {
            !is_command(character)
                && !is_hidden_character(character)
                && !is_variation_selector(character)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_keep_accents_when_text_is_utf8() {
        // Arrange
        let bytes = "\u{FEFF}Liste d'été\r\nPêches".as_bytes();

        // Act
        let text = decoded(bytes);

        // Assert
        assert_eq!(text.as_deref(), Some("Liste d'été\nPêches"));
    }

    #[test]
    fn should_keep_accents_and_euro_when_text_is_windows_1252() {
        // Arrange
        let bytes = b"Caf\xE9;12 \x80";

        // Act
        let text = decoded(bytes);

        // Assert
        assert_eq!(text.as_deref(), Some("Café;12 €"));
    }

    #[test]
    fn should_decode_text_when_utf16_little_endian() {
        // Arrange
        let bytes = [0xFF, 0xFE, 0xE9, 0x00, 0x21, 0x00];

        // Act
        let text = decoded(&bytes);

        // Assert
        assert_eq!(text.as_deref(), Some("é!"));
    }

    #[test]
    fn should_decode_text_when_utf16_big_endian() {
        // Arrange
        let bytes = [0xFE, 0xFF, 0x00, 0xE9, 0x00, 0x21];

        // Act
        let text = decoded(&bytes);

        // Assert
        assert_eq!(text.as_deref(), Some("é!"));
    }

    #[test]
    fn should_refuse_content_when_it_holds_a_null() {
        // Arrange
        let bytes = b"PK\x03\x04\x00\x00donnees";

        // Act
        let text = decoded(bytes);

        // Assert
        assert_eq!(text, None);
    }

    #[test]
    fn should_refuse_content_when_control_characters_abound() {
        // Arrange
        let bytes = b"\x01\x02\x03\x04abc";

        // Act
        let text = decoded(bytes);

        // Assert
        assert_eq!(text, None);
    }

    #[test]
    fn should_drop_hidden_characters_when_text_carries_some() {
        // Arrange
        let bytes = "Bon\u{200B}jour \u{202E}toi\u{E0041}".as_bytes();

        // Act
        let text = decoded(bytes);

        // Assert
        assert_eq!(text.as_deref(), Some("Bonjour toi"));
    }

    #[test]
    fn should_give_empty_text_when_file_is_empty() {
        // Arrange
        let bytes = b"";

        // Act
        let text = decoded(bytes);

        // Assert
        assert_eq!(text.as_deref(), Some(""));
    }
}
