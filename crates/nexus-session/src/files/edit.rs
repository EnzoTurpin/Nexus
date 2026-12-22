//! Modification d'un fichier texte : seul le passage demandé change. L'encodage, la marque d'ordre
//! et les fins de ligne du reste sont gardés à l'octet près.

use nexus_agent::FileError;

use super::text::{Encoding, raw};

/// Contenu de `bytes` où `old` devient `new`, ou suivi de `new` si `old` est vide. `old` et `new`
/// ont des fins de ligne en `\n`.
///
/// # Errors
///
/// [`FileError::NotUnique`] si `old` n'y est pas exactement une fois, [`FileError::Encoding`] si le
/// fichier ou `new` ne peut pas s'écrire dans l'encodage du fichier, [`FileError::NotText`].
pub(super) fn edited(bytes: &[u8], old: &str, new: &str) -> Result<Vec<u8>, FileError> {
    let (encoding, text) = raw(bytes).ok_or(FileError::NotText)?;
    // Un fichier abîmé ne se réécrit pas : ses octets illisibles seraient perdus.
    if encode(encoding, &text).as_deref() != Some(bytes) {
        return Err(FileError::Encoding);
    }
    let is_windows = text.contains("\r\n");
    let new = if is_windows {
        new.replace('\n', "\r\n")
    } else {
        new.to_owned()
    };
    let changed = if old.is_empty() {
        appended(&text, &new, is_windows)
    } else {
        let found = only_match(&text, old).ok_or(FileError::NotUnique)?;
        format!("{}{new}{}", &text[..found.start], &text[found.end..])
    };
    encode(encoding, &changed).ok_or(FileError::Encoding)
}

fn appended(text: &str, new: &str, is_windows: bool) -> String {
    let separator = match (text.is_empty() || text.ends_with('\n'), is_windows) {
        (true, _) => "",
        (false, true) => "\r\n",
        (false, false) => "\n",
    };
    format!("{text}{separator}{new}")
}

/// Place de `old` dans `text`, s'il y est une seule fois, avec l'une ou l'autre fin de ligne.
fn only_match(text: &str, old: &str) -> Option<std::ops::Range<usize>> {
    let mut wanted = vec![old.to_owned()];
    if old.contains('\n') {
        wanted.push(old.replace('\n', "\r\n"));
    }
    let mut found: Vec<_> = wanted
        .iter()
        .flat_map(|wanted| places(text, wanted))
        .collect();
    // Un passage qui commence par une fin de ligne se trouve sous ses deux formes au même endroit.
    // La plus longue, avec `\r\n`, est la bonne.
    if let [short, long] = found.as_slice()
        && short.end == long.end
    {
        found.remove(0);
    }
    let only = found.pop()?;
    found.is_empty().then_some(only)
}

/// Toutes les places de `wanted`, même quand elles se chevauchent.
fn places(text: &str, wanted: &str) -> impl Iterator<Item = std::ops::Range<usize>> {
    text.char_indices()
        .filter(move |&(start, _)| text[start..].starts_with(wanted))
        .map(move |(start, _)| start..start + wanted.len())
}

fn encode(encoding: Encoding, text: &str) -> Option<Vec<u8>> {
    let units = |to_bytes: fn(u16) -> [u8; 2], mark: [u8; 2]| {
        let body = text.encode_utf16().flat_map(to_bytes);
        mark.into_iter().chain(body).collect()
    };
    match encoding {
        Encoding::Utf8 => Some(text.as_bytes().to_vec()),
        Encoding::Utf8Marked => Some([&[0xEF, 0xBB, 0xBF], text.as_bytes()].concat()),
        Encoding::Utf16Little => Some(units(u16::to_le_bytes, [0xFF, 0xFE])),
        Encoding::Utf16Big => Some(units(u16::to_be_bytes, [0xFE, 0xFF])),
        Encoding::Windows1252 => text.chars().map(super::text::windows_1252_byte).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_change_only_the_passage_when_it_is_unique() {
        // Arrange
        let bytes = "pain\nlait\noeufs\n".as_bytes();

        // Act
        let changed = edited(bytes, "lait", "beurre");

        // Assert
        assert_eq!(changed, Ok(b"pain\nbeurre\noeufs\n".to_vec()));
    }

    #[test]
    fn should_keep_windows_line_ends_when_passage_spans_lines() {
        // Arrange
        let bytes = b"a\r\nb\r\nc\r\n";

        // Act
        let changed = edited(bytes, "a\nb", "x\ny\nz");

        // Assert
        assert_eq!(changed, Ok(b"x\r\ny\r\nz\r\nc\r\n".to_vec()));
    }

    #[test]
    fn should_find_passage_when_it_starts_with_a_windows_line_end() {
        // Arrange
        let bytes = b"a\r\nfoo";

        // Act
        let changed = edited(bytes, "\nfoo", "\nbar");

        // Assert
        assert_eq!(changed, Ok(b"a\r\nbar".to_vec()));
    }

    #[test]
    fn should_refuse_when_passage_is_absent_or_repeated() {
        // Arrange
        let bytes = b"aaa b";

        // Act
        let changed = [
            edited(bytes, "z", "x"),
            edited(bytes, "aa", "x"),
            edited(bytes, "a", "x"),
        ];

        // Assert
        assert_eq!(changed, [const { Err(FileError::NotUnique) }; 3]);
    }

    #[test]
    fn should_add_on_its_own_line_when_nothing_is_replaced() {
        // Arrange
        let files: [&[u8]; 3] = [b"a", b"a\r\nb", b""];

        // Act
        let changed = files.map(|bytes| edited(bytes, "", "fin"));

        // Assert
        let expected: [&[u8]; 3] = [b"a\nfin", b"a\r\nb\r\nfin", b"fin"];
        assert_eq!(changed, expected.map(|bytes| Ok(bytes.to_vec())));
    }

    #[test]
    fn should_keep_encoding_when_file_is_not_plain_utf8() {
        // Arrange
        let files: [&[u8]; 4] = [b"\xEF\xBB\xBFa", b"\xFF\xFEa\0", b"\xFE\xFF\0a", b"\xE9 a"];

        // Act
        let changed = files.map(|bytes| edited(bytes, "a", "é"));

        // Assert
        let expected: [&[u8]; 4] = [
            b"\xEF\xBB\xBF\xC3\xA9",
            b"\xFF\xFE\xE9\0",
            b"\xFE\xFF\0\xE9",
            b"\xE9 \xE9",
        ];
        assert_eq!(changed, expected.map(|bytes| Ok(bytes.to_vec())));
    }

    #[test]
    fn should_refuse_when_character_does_not_exist_in_the_encoding() {
        // Arrange
        let bytes = b"\xE9 a";

        // Act
        let changed = edited(bytes, "a", "日");

        // Assert
        assert_eq!(changed, Err(FileError::Encoding));
    }

    #[test]
    fn should_refuse_when_file_holds_unreadable_bytes() {
        // Arrange : UTF-8 abîmé après sa marque d'ordre, UTF-16 coupé, octet sans caractère.
        let files: [&[u8]; 3] = [b"\xEF\xBB\xBF\xFFabcdef", b"\xFF\xFEa\0b", b"\x81 abc"];

        // Act
        let changed = files.map(|bytes| edited(bytes, "", "x"));

        // Assert
        assert_eq!(changed, [const { Err(FileError::Encoding) }; 3]);
    }
}
