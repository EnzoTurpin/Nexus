//! Codes stables sous lesquels les types de la politique sont enregistrés.
//!
//! Ces textes sont écrits dans les bases : ils ne changent jamais, même si une variante est
//! renommée dans le code. Une nouvelle variante reçoit un nouveau code.

use std::str::FromStr;

use crate::policy::{Autonomy, Decision, RiskLevel};

/// Code lu dans une base qui ne correspond à aucune variante connue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("code stocké inconnu")]
pub struct UnknownCode;

impl RiskLevel {
    /// Code stocké du niveau de risque.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Reversible => "reversible",
            Self::Sensitive => "sensitive",
            Self::Critical => "critical",
        }
    }
}

impl Decision {
    /// Code stocké de la décision.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Confirm => "confirm",
            Self::Deny => "deny",
        }
    }
}

impl Autonomy {
    /// Code stocké de l'autonomie.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Cautious => "cautious",
            Self::Free => "free",
        }
    }
}

impl FromStr for Autonomy {
    type Err = UnknownCode;

    fn from_str(code: &str) -> Result<Self, Self::Err> {
        match code {
            "cautious" => Ok(Self::Cautious),
            "free" => Ok(Self::Free),
            _ => Err(UnknownCode),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_parse_free_when_stored_text_is_free() {
        // Arrange
        let code = Autonomy::Free.as_str();

        // Act
        let autonomy = code.parse::<Autonomy>();

        // Assert
        assert_eq!(autonomy, Ok(Autonomy::Free));
    }

    #[test]
    fn should_parse_cautious_when_stored_text_is_cautious() {
        // Arrange
        let code = Autonomy::Cautious.as_str();

        // Act
        let autonomy = code.parse::<Autonomy>();

        // Assert
        assert_eq!(autonomy, Ok(Autonomy::Cautious));
    }

    #[test]
    fn should_reject_autonomy_when_stored_text_unknown() {
        // Arrange
        let code = "autonomous";

        // Act
        let autonomy = code.parse::<Autonomy>();

        // Assert
        assert_eq!(autonomy, Err(UnknownCode));
    }

    #[test]
    fn should_give_stable_texts_when_risk_levels_stored() {
        // Arrange
        let risks = [
            RiskLevel::Read,
            RiskLevel::Reversible,
            RiskLevel::Sensitive,
            RiskLevel::Critical,
        ];

        // Act
        let codes = risks.map(RiskLevel::as_str);

        // Assert
        assert_eq!(codes, ["read", "reversible", "sensitive", "critical"]);
    }

    #[test]
    fn should_give_stable_texts_when_decisions_stored() {
        // Arrange
        let decisions = [Decision::Allow, Decision::Confirm, Decision::Deny];

        // Act
        let codes = decisions.map(Decision::as_str);

        // Assert
        assert_eq!(codes, ["allow", "confirm", "deny"]);
    }
}
