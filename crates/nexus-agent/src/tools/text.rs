//! Validation des textes fournis par le modèle : ils sont montrés à l'utilisateur pour
//! confirmation, et ne doivent rien pouvoir y cacher ni y inverser.

use crate::confirmation::{is_hidden_character, is_variation_selector};
use crate::tools::ToolError;

const FORBIDDEN_CHARACTER: &str = "le texte contient un saut de ligne ou un caractère invisible";

/// Texte débarrassé de ses blancs aux extrémités, non vide, sur une ligne, sans caractère
/// invisible, et d'au plus `max` caractères.
pub(crate) fn checked_text(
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

/// Texte à écrire dans un fichier : ses lignes et ses tabulations sont gardées, les fins de ligne
/// deviennent `\n`, et il peut être vide. Il n'a ni caractère invisible, ni plus de `max` caractères.
pub(crate) fn checked_lines(
    text: &str,
    max: usize,
    too_long: &'static str,
) -> Result<String, ToolError> {
    let text = text.replace("\r\n", "\n");
    let is_hidden = |character| is_forbidden(character) && !matches!(character, '\n' | '\t');
    if text.chars().any(is_hidden) || has_repeated_selector(&text) {
        return Err(ToolError::InvalidInput(
            "le texte contient un caractère invisible",
        ));
    }
    if text.chars().count() > max {
        return Err(ToolError::InvalidInput(too_long));
    }
    Ok(text)
}

fn is_forbidden(character: char) -> bool {
    character.is_control() || is_hidden_character(character)
}

/// Un emoji ne prend qu'un sélecteur de variante : deux à la suite ne servent qu'à cacher.
fn has_repeated_selector(text: &str) -> bool {
    text.chars()
        .zip(text.chars().skip(1))
        .any(|(first, second)| is_variation_selector(first) && is_variation_selector(second))
}

/// Texte comparé sans tenir compte de la casse, des accents ni de la forme de
/// l'apostrophe : « Outil Capture d’écran » se retrouve en tapant « capture d'ecran ».
#[must_use]
pub fn folded(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .chars()
        // Un nom venu d'un Mac porte ses accents à part, après la lettre.
        .filter(|character| !('\u{300}'..='\u{36F}').contains(character))
        .map(fold)
        .collect()
}

const fn fold(character: char) -> char {
    match character {
        'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
        'ç' => 'c',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' | 'í' => 'i',
        'ô' | 'ö' | 'ó' | 'õ' => 'o',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        'ñ' => 'n',
        '\u{2019}' => '\'',
        other => other,
    }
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
