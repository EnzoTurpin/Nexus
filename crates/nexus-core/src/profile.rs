//! Profil d'un utilisateur de NEXUS (ADR-0007).
//!
//! Un profil porte ses réglages de sécurité : autonomie, capacités consenties et budget mensuel.
//! Le PIN, facultatif, est géré ailleurs ; un profil sans PIN accepte donc qu'on change ses
//! réglages sans le ressaisir, ce que l'ADR-0007 assume.
//!
//! Le nom affiché est une donnée personnelle : son `Debug` est masqué pour qu'il ne finisse jamais
//! dans un journal. Seul le [`ProfileId`] identifie un profil dans les journaux.

use std::fmt;
use std::str::FromStr;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::budget::MicroUsd;
use crate::capability::CapabilitySet;
use crate::policy::Autonomy;
use crate::profile_id::ProfileId;

/// Nom affiché d'un profil, sans espaces autour.
#[derive(Clone, PartialEq, Eq)]
pub struct DisplayName(String);

/// Raison du refus d'un nom affiché.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DisplayNameError {
    #[error("nom affiché vide")]
    Empty,
    #[error("nom affiché trop long")]
    TooLong,
    #[error("nom affiché avec un caractère hors de l'alphabet latin")]
    ForbiddenCharacter,
}

impl DisplayName {
    /// Longueur maximale, en caractères.
    pub const MAX_CHARS: usize = 40;

    /// Renvoie le nom, pour l'affichage uniquement.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Vrai si les deux noms se lisent pareil à l'écran de choix : même texte une fois la casse,
    /// les accents, les variantes de compatibilité (pleine chasse, ligatures) et les espaces
    /// répétés ignorés. Deux profils ne peuvent pas porter des noms semblables (ADR-0014).
    #[must_use]
    pub fn looks_like(&self, other: &Self) -> bool {
        likeness_key(&self.0) == likeness_key(&other.0)
    }
}

/// Ramène les caractères que les polices sans empattement confondent à une même forme.
const fn confusable(character: char) -> char {
    match character {
        'i' | '1' => 'l',
        '0' => 'o',
        '\u{2019}' => '\'',
        other => other,
    }
}

fn likeness_key(name: &str) -> String {
    // Minuscules avant la décomposition : « İ » donne un point combinant, retiré ensuite.
    let folded: String = name
        .chars()
        .flat_map(char::to_lowercase)
        .collect::<String>()
        .nfkd()
        .filter(|character| !is_combining_mark(*character))
        .map(confusable)
        .collect();
    folded.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl FromStr for DisplayName {
    type Err = DisplayNameError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(DisplayNameError::Empty);
        }
        if trimmed.chars().count() > Self::MAX_CHARS {
            return Err(DisplayNameError::TooLong);
        }
        if !trimmed.chars().all(is_allowed_char) {
            return Err(DisplayNameError::ForbiddenCharacter);
        }
        Ok(Self(trimmed.to_owned()))
    }
}

/// Lettres latines (accentuées comprises), chiffres, espace, tiret et apostrophe. Une liste
/// blanche plutôt qu'une liste noire : un nom ne peut ni cacher de caractère invisible, ni imiter
/// un autre avec des lettres d'une autre écriture (« а » cyrillique pour « a »).
fn is_allowed_char(character: char) -> bool {
    character.is_ascii_alphanumeric()
        || matches!(
            character,
            ' ' | '-' | '\'' | '\u{2019}'
                | '\u{C0}'..='\u{D6}'
                | '\u{D8}'..='\u{F6}'
                | '\u{F8}'..='\u{24F}'
                | '\u{300}'..='\u{36F}'
                | '\u{1E00}'..='\u{1EFF}'
        )
}

impl fmt::Debug for DisplayName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("DisplayName(<masqué>)")
    }
}

/// Profil et réglages de sécurité.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// Identifiant technique, stable.
    pub id: ProfileId,
    /// Nom montré à l'utilisateur.
    pub display_name: DisplayName,
    /// Autonomie accordée à NEXUS.
    pub autonomy: Autonomy,
    /// Capacités consenties.
    pub capabilities: CapabilitySet,
    /// Budget mensuel ; aucun tant qu'il n'est pas réglé.
    pub monthly_budget: Option<MicroUsd>,
}

impl Profile {
    /// Crée un profil prudent, avec les capacités par défaut et sans budget.
    #[must_use]
    pub const fn new(id: ProfileId, display_name: DisplayName) -> Self {
        Self {
            id,
            display_name,
            autonomy: Autonomy::Cautious,
            capabilities: CapabilitySet::new_profile_default(),
            monthly_budget: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_profile() -> Profile {
        Profile::new(
            "id-a".parse().expect("identifiant de test valide"),
            "Melvyn".parse().expect("nom de test valide"),
        )
    }

    fn name(text: &str) -> DisplayName {
        text.parse().expect("nom de test valide")
    }

    #[test]
    fn should_look_alike_when_names_differ_by_case_accents_or_spaces() {
        // Arrange
        let maman = name("Maman");
        let variants = ["maman", "MAMAN", "Mamàn", "Mâmän"];

        // Act
        let alike: Vec<bool> = variants
            .iter()
            .map(|text| maman.looks_like(&name(text)))
            .collect();

        // Assert
        assert_eq!(alike, [true, true, true, true]);
    }

    #[test]
    fn should_look_alike_when_inner_spaces_are_repeated() {
        // Act
        let alike = name("Jean  Paul").looks_like(&name("jean paul"));

        // Assert
        assert!(alike);
    }

    #[test]
    fn should_not_look_alike_when_letters_differ() {
        // Act
        let alike = name("Melvyn").looks_like(&name("Melvin"));

        // Assert
        assert!(!alike);
    }

    #[test]
    fn should_trim_display_name_when_surrounded_by_spaces() {
        // Arrange
        let text = "  Maman  ";

        // Act
        let name: DisplayName = text.parse().expect("nom de test valide");

        // Assert
        assert_eq!(name.as_str(), "Maman");
    }

    #[test]
    fn should_accept_display_name_when_accented() {
        // Arrange
        let text = "Hélène";

        // Act
        let name = text.parse::<DisplayName>();

        // Assert
        assert!(name.is_ok());
    }

    #[test]
    fn should_accept_display_name_when_exactly_40_accented_characters() {
        // Arrange
        let text = "é".repeat(DisplayName::MAX_CHARS);

        // Act
        let name = text.parse::<DisplayName>();

        // Assert
        assert!(name.is_ok());
    }

    #[test]
    fn should_reject_display_name_when_blank() {
        // Arrange
        let text = "   ";

        // Act
        let name = text.parse::<DisplayName>();

        // Assert
        assert_eq!(name, Err(DisplayNameError::Empty));
    }

    #[test]
    fn should_reject_display_name_when_longer_than_40_characters() {
        // Arrange
        let text = "a".repeat(DisplayName::MAX_CHARS + 1);

        // Act
        let name = text.parse::<DisplayName>();

        // Assert
        assert_eq!(name, Err(DisplayNameError::TooLong));
    }

    #[test]
    fn should_reject_display_name_when_control_character() {
        // Arrange
        let text = "Mel\u{7}vyn";

        // Act
        let name = text.parse::<DisplayName>();

        // Assert
        assert_eq!(name, Err(DisplayNameError::ForbiddenCharacter));
    }

    #[test]
    fn should_reject_display_name_when_direction_override_character() {
        // Arrange
        let text = "Mel\u{202E}vyn";

        // Act
        let name = text.parse::<DisplayName>();

        // Assert
        assert_eq!(name, Err(DisplayNameError::ForbiddenCharacter));
    }

    #[test]
    fn should_reject_display_name_when_letter_from_another_script() {
        // Arrange : « а » cyrillique, « Ρ » grec, « Ｍ » pleine chasse.
        let imitations = ["M\u{430}man", "\u{3A1}aul", "\u{FF2D}aman"];

        // Act
        let parsed: Vec<_> = imitations
            .iter()
            .map(|text| text.parse::<DisplayName>())
            .collect();

        // Assert
        assert!(
            parsed
                .iter()
                .all(|name| *name == Err(DisplayNameError::ForbiddenCharacter))
        );
    }

    #[test]
    fn should_accept_display_name_when_hyphen_and_apostrophes() {
        // Act
        let parsed = ["Jean-Paul", "N'Golo", "D\u{2019}Artagnan"].map(str::parse::<DisplayName>);

        // Assert
        assert!(parsed.iter().all(Result::is_ok));
    }

    #[test]
    fn should_look_alike_when_capital_i_imitates_lowercase_l() {
        // Act
        let alike =
            [name("MeIvyn"), name("Me1vyn")].map(|imitation| imitation.looks_like(&name("Melvyn")));

        // Assert
        assert_eq!(alike, [true, true]);
    }

    #[test]
    fn should_reject_display_name_when_invisible_filler_or_tag() {
        // Arrange
        let disguised = [
            "Maman\u{E0041}",
            "Maman\u{3164}",
            "Maman\u{2800}",
            "Maman\u{FE0F}",
        ];

        // Act
        let parsed: Vec<_> = disguised
            .iter()
            .map(|text| text.parse::<DisplayName>())
            .collect();

        // Assert
        assert!(
            parsed
                .iter()
                .all(|name| *name == Err(DisplayNameError::ForbiddenCharacter))
        );
    }

    #[test]
    fn should_look_alike_when_dotted_capital_i_is_lowercased() {
        // Act
        let alike = name("İlona").looks_like(&name("ilona"));

        // Assert
        assert!(alike);
    }

    #[test]
    fn should_reject_display_name_when_zero_width_space() {
        // Arrange
        let text = "Mel\u{200B}vyn";

        // Act
        let name = text.parse::<DisplayName>();

        // Assert
        assert_eq!(name, Err(DisplayNameError::ForbiddenCharacter));
    }

    #[test]
    fn should_hide_display_name_when_formatted_for_debug() {
        // Arrange
        let profile = new_profile();

        // Act
        let debug = format!("{profile:?}");

        // Assert
        assert!(!debug.contains("Melvyn"));
    }

    #[test]
    fn should_start_cautious_when_profile_is_new() {
        // Arrange
        let profile = new_profile();

        // Act
        let autonomy = profile.autonomy;

        // Assert
        assert_eq!(autonomy, Autonomy::Cautious);
    }

    #[test]
    fn should_start_with_default_capabilities_when_profile_is_new() {
        // Arrange
        let profile = new_profile();

        // Act
        let capabilities = profile.capabilities;

        // Assert
        assert_eq!(capabilities, CapabilitySet::new_profile_default());
    }

    #[test]
    fn should_have_no_budget_when_profile_is_new() {
        // Arrange
        let profile = new_profile();

        // Act
        let budget = profile.monthly_budget;

        // Assert
        assert_eq!(budget, None);
    }
}
