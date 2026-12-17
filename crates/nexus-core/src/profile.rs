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
    #[error("nom affiché avec un caractère de contrôle ou invisible")]
    ControlCharacter,
}

impl DisplayName {
    /// Longueur maximale, en caractères.
    pub const MAX_CHARS: usize = 40;

    /// Renvoie le nom, pour l'affichage uniquement.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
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
        if trimmed.chars().any(is_forbidden_char) {
            return Err(DisplayNameError::ControlCharacter);
        }
        Ok(Self(trimmed.to_owned()))
    }
}

/// Caractères de contrôle, et caractères invisibles qui changent le sens d'écriture ou cachent du
/// texte : ils permettraient à un nom d'en imiter un autre à l'écran.
fn is_forbidden_char(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{AD}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}'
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
        assert_eq!(name, Err(DisplayNameError::ControlCharacter));
    }

    #[test]
    fn should_reject_display_name_when_direction_override_character() {
        // Arrange
        let text = "Mel\u{202E}vyn";

        // Act
        let name = text.parse::<DisplayName>();

        // Assert
        assert_eq!(name, Err(DisplayNameError::ControlCharacter));
    }

    #[test]
    fn should_reject_display_name_when_zero_width_space() {
        // Arrange
        let text = "Mel\u{200B}vyn";

        // Act
        let name = text.parse::<DisplayName>();

        // Assert
        assert_eq!(name, Err(DisplayNameError::ControlCharacter));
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
