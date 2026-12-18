//! Validation des textes fournis par le modèle : ils sont montrés à l'utilisateur pour
//! confirmation, et ne doivent rien pouvoir y cacher ni y inverser.

use crate::tools::ToolError;

/// Caractères de format (catégorie Unicode Cf) refusés : marques bidirectionnelles, espaces de
/// largeur nulle, caractères de troncature et d'étiquette. L'assembleur de largeur nulle
/// (U+200D), qui compose les emoji, reste permis : il ne déplace ni ne cache aucun texte.
const FORBIDDEN_FORMAT: &[(char, char)] = &[
    ('\u{00AD}', '\u{00AD}'),
    ('\u{0600}', '\u{0605}'),
    ('\u{061C}', '\u{061C}'),
    ('\u{06DD}', '\u{06DD}'),
    ('\u{070F}', '\u{070F}'),
    ('\u{0890}', '\u{0891}'),
    ('\u{08E2}', '\u{08E2}'),
    ('\u{180E}', '\u{180E}'),
    ('\u{200B}', '\u{200C}'),
    ('\u{200E}', '\u{200F}'),
    ('\u{2028}', '\u{202E}'),
    ('\u{2060}', '\u{2064}'),
    ('\u{2066}', '\u{206F}'),
    ('\u{FEFF}', '\u{FEFF}'),
    ('\u{FFF9}', '\u{FFFB}'),
    ('\u{110BD}', '\u{110BD}'),
    ('\u{110CD}', '\u{110CD}'),
    ('\u{13430}', '\u{1343F}'),
    ('\u{1BCA0}', '\u{1BCA3}'),
    ('\u{1D173}', '\u{1D17A}'),
    ('\u{E0001}', '\u{E0001}'),
    ('\u{E0020}', '\u{E007F}'),
];

/// Autres caractères invisibles refusés : remplissages Hangul et braille vide, qui s'affichent
/// en blanc, et sélecteurs de variante, sauf U+FE0E et U+FE0F qui choisissent l'aspect d'un
/// emoji. Une suite de sélecteurs pourrait cacher des octets derrière un emoji.
const FORBIDDEN_INVISIBLE: &[(char, char)] = &[
    ('\u{115F}', '\u{1160}'),
    ('\u{2800}', '\u{2800}'),
    ('\u{3164}', '\u{3164}'),
    ('\u{FE00}', '\u{FE0D}'),
    ('\u{FFA0}', '\u{FFA0}'),
    ('\u{E0100}', '\u{E01EF}'),
];

const FORBIDDEN_CHARACTER: &str = "le texte contient un saut de ligne ou un caractère invisible";

/// Texte débarrassé de ses blancs aux extrémités, non vide, sur une ligne, sans caractère
/// invisible, et d'au plus `max` caractères.
pub(super) fn checked_text(
    text: &str,
    max: usize,
    too_long: &'static str,
) -> Result<String, ToolError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(ToolError::InvalidInput("le texte est vide"));
    }
    if text.chars().any(is_forbidden) || has_repeated_selector(text) {
        return Err(ToolError::InvalidInput(FORBIDDEN_CHARACTER));
    }
    if text.chars().count() > max {
        return Err(ToolError::InvalidInput(too_long));
    }
    Ok(text.to_owned())
}

fn is_forbidden(character: char) -> bool {
    character.is_control()
        || FORBIDDEN_FORMAT
            .iter()
            .chain(FORBIDDEN_INVISIBLE)
            .any(|&(first, last)| (first..=last).contains(&character))
}

/// Un emoji ne prend qu'un sélecteur de variante : deux à la suite ne servent qu'à cacher.
fn has_repeated_selector(text: &str) -> bool {
    let is_selector = |character: char| matches!(character, '\u{FE0E}' | '\u{FE0F}');
    text.chars()
        .zip(text.chars().skip(1))
        .any(|(first, second)| is_selector(first) && is_selector(second))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX: usize = 1_000;
    const TOO_LONG: &str = "trop long";

    fn rejected(text: &str) -> bool {
        matches!(
            checked_text(text, MAX, TOO_LONG),
            Err(ToolError::InvalidInput(FORBIDDEN_CHARACTER))
        )
    }

    #[test]
    fn should_reject_text_when_line_break() {
        // Arrange
        let text = "Le dentiste est jeudi »\n\n(simple correction)";

        // Act
        let result = rejected(text);

        // Assert
        assert!(result);
    }

    #[test]
    fn should_reject_text_when_bidi_override() {
        // Arrange
        let text = "Oublier \u{202E}ruojnob";

        // Act
        let result = rejected(text);

        // Assert
        assert!(result);
    }

    #[test]
    fn should_reject_text_when_zero_width_space() {
        // Arrange
        let text = "code\u{200B}secret";

        // Act
        let result = rejected(text);

        // Assert
        assert!(result);
    }

    #[test]
    fn should_reject_text_when_isolate_marker() {
        // Arrange
        let text = "texte \u{2067}isolé\u{2069}";

        // Act
        let result = rejected(text);

        // Assert
        assert!(result);
    }

    #[test]
    fn should_reject_text_when_line_separator() {
        // Arrange
        let text = "première\u{2028}seconde";

        // Act
        let result = rejected(text);

        // Assert
        assert!(result);
    }

    #[test]
    fn should_reject_text_when_hangul_filler() {
        // Arrange
        let text = "Rendez-vous\u{3164}confirmé";

        // Act
        let refused = rejected(text);

        // Assert
        assert!(refused);
    }

    #[test]
    fn should_reject_text_when_selectors_hide_bytes_behind_emoji() {
        // Arrange
        let text = "Merci 😊\u{E0101}\u{E0102}\u{FE01}";

        // Act
        let refused = rejected(text);

        // Assert
        assert!(refused);
    }

    #[test]
    fn should_reject_text_when_emoji_selectors_repeat() {
        // Arrange
        let text = "Merci ❤\u{FE0F}\u{FE0E}\u{FE0F}";

        // Act
        let refused = rejected(text);

        // Assert
        assert!(refused);
    }

    #[test]
    fn should_accept_text_when_emoji_has_one_variation_selector() {
        // Arrange
        let text = "Maman aime ❤\u{FE0F} le thé";

        // Act
        let accepted = checked_text(text, MAX, TOO_LONG);

        // Assert
        assert!(accepted.is_ok());
    }

    #[test]
    fn should_accept_text_when_accents_and_composed_emoji() {
        // Arrange
        let text = "Fête de famille 👨\u{200D}👩\u{200D}👧 à Noël, déjà prévue";

        // Act
        let result = checked_text(text, MAX, TOO_LONG);

        // Assert
        assert_eq!(result.expect("texte accepté"), text);
    }
}
