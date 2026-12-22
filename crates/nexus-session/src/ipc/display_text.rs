//! Texte cité dans une demande de confirmation, préparé pour l'affichage.
//!
//! Le détail vient du modèle (contenu d'un souvenir, requête). Les outils le valident déjà
//! (`checked_text` de l'agent) ; le cœur le vérifie encore à la frontière de l'interface, pour
//! tout outil futur et pour un texte relu de la base (`replaced`) : il ne doit ni masquer une
//! partie de ce qu'il dit, ni retourner l'ordre de lecture, ni être trop long pour être lu.

use nexus_agent::confirmation::{is_hidden_character, is_variation_selector};

/// Longueur maximale d'un texte de confirmation, en caractères, celle d'un texte écrit dans un
/// fichier ; la boîte le fait défiler en entier. Au-delà, la demande est
/// refusée sans être posée, plutôt que de faire approuver un texte coupé.
pub(crate) const MAX_CONFIRMATION_TEXT_CHARS: usize = 8_000;

/// Marque visible d'un caractère retiré : l'utilisateur voit que le texte a été modifié.
const REPLACEMENT: char = '\u{FFFD}';

/// Le texte tient dans la boîte de confirmation.
pub(crate) fn fits_confirmation(text: &str) -> bool {
    text.chars().nth(MAX_CONFIRMATION_TEXT_CHARS).is_none()
}

/// `text` où chaque caractère de contrôle, de sens d'écriture, invisible ou sélecteur de variante
/// répété devient une marque visible. Les sauts de ligne restent (CRLF et CR deviennent LF) ; une
/// tabulation devient une espace.
pub(crate) fn display_text(text: &str) -> String {
    // Un saut de ligne Windows (CRLF) compte pour un seul saut de ligne.
    let text = text.replace("\r\n", "\n");
    let mut previous = None;
    text.chars()
        .map(|character| {
            let shown = displayed(character, previous);
            previous = Some(character);
            shown
        })
        .collect()
}

fn displayed(character: char, previous: Option<char>) -> char {
    let repeated_selector =
        is_variation_selector(character) && previous.is_some_and(is_variation_selector);
    match character {
        '\n' | '\r' => '\n',
        '\t' => ' ',
        _ if character.is_control() || is_hidden_character(character) || repeated_selector => {
            REPLACEMENT
        }
        _ => character,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_keep_text_when_it_is_plain() {
        // Arrange
        let text = "Maman aime le thé\nà la menthe 🍵";

        // Act
        let shown = display_text(text);

        // Assert
        assert_eq!(shown, text);
    }

    #[test]
    fn should_mark_direction_override_when_text_reverses_reading_order() {
        // Arrange
        let text = "facture\u{202E}fdp.exe";

        // Act
        let shown = display_text(text);

        // Assert
        assert_eq!(shown, "facture\u{FFFD}fdp.exe");
    }

    #[test]
    fn should_mark_control_characters_when_text_holds_them() {
        // Arrange
        let text = "a\u{0007}b\u{0085}c";

        // Act
        let shown = display_text(text);

        // Assert
        assert_eq!(shown, "a\u{FFFD}b\u{FFFD}c");
    }

    #[test]
    fn should_keep_one_line_break_when_text_uses_windows_line_endings() {
        // Arrange
        let text = "a\r\nb\rc";

        // Act
        let shown = display_text(text);

        // Assert
        assert_eq!(shown, "a\nb\nc");
    }

    #[test]
    fn should_mark_invisible_characters_when_text_hides_content() {
        // Arrange
        let text = "ok\u{200B}\u{2063}\u{FEFF}\u{E0041}\u{034F}\u{180B}";

        // Act
        let shown = display_text(text);

        // Assert
        assert_eq!(shown, format!("ok{}", "\u{FFFD}".repeat(6)));
    }

    #[test]
    fn should_mark_second_selector_when_an_emoji_carries_two() {
        // Arrange
        let text = "❤\u{FE0F}\u{FE0E}";

        // Act
        let shown = display_text(text);

        // Assert
        assert_eq!(shown, "❤\u{FE0F}\u{FFFD}");
    }

    #[test]
    fn should_keep_emoji_joiner_when_text_holds_a_family_emoji() {
        // Arrange
        let text = "👩\u{200D}👧";

        // Act
        let shown = display_text(text);

        // Assert
        assert_eq!(shown, text);
    }

    #[test]
    fn should_turn_tab_into_space_when_text_holds_one() {
        // Arrange
        let text = "a\tb";

        // Act
        let shown = display_text(text);

        // Assert
        assert_eq!(shown, "a b");
    }

    #[test]
    fn should_fit_when_text_is_at_the_limit() {
        // Arrange
        let text = "é".repeat(MAX_CONFIRMATION_TEXT_CHARS);

        // Act
        let fits = fits_confirmation(&text);

        // Assert
        assert!(fits);
    }

    #[test]
    fn should_not_fit_when_text_is_over_the_limit() {
        // Arrange
        let text = "é".repeat(MAX_CONFIRMATION_TEXT_CHARS + 1);

        // Act
        let fits = fits_confirmation(&text);

        // Assert
        assert!(!fits);
    }
}
