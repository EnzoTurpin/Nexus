//! Identifiant technique d'un profil.
//!
//! Il nomme le fichier de la base du profil (ADR-0006) et peut apparaître dans les journaux. Il
//! reste distinct du nom affiché, qui est une donnée personnelle. Sa forme le rend sûr comme nom de
//! fichier sous Windows : minuscules ASCII, chiffres et tirets intérieurs, sans nom réservé.

use std::fmt;
use std::str::FromStr;

/// Noms que Windows réserve à des périphériques, inutilisables comme nom de fichier.
const RESERVED_NAMES: [&str; 4] = ["con", "prn", "aux", "nul"];
/// Préfixes de ports suivis d'un chiffre (`com0` à `com9`, `lpt0` à `lpt9`), réservés eux aussi.
const RESERVED_PORT_PREFIXES: [&str; 2] = ["com", "lpt"];

/// Identifiant validé d'un profil.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProfileId(String);

/// Raison du refus d'un identifiant de profil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProfileIdError {
    #[error("identifiant de profil vide")]
    Empty,
    #[error("identifiant de profil trop long")]
    TooLong,
    #[error("identifiant de profil avec un caractère non autorisé")]
    InvalidCharacter,
    #[error("identifiant de profil qui commence ou finit par un tiret")]
    EdgeHyphen,
    #[error("identifiant de profil réservé par Windows")]
    ReservedName,
}

impl ProfileId {
    /// Longueur maximale, en caractères.
    pub const MAX_LEN: usize = 32;

    /// Renvoie l'identifiant sous forme de texte.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for ProfileId {
    type Err = ProfileIdError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text.is_empty() {
            return Err(ProfileIdError::Empty);
        }
        if !text.bytes().all(is_allowed_byte) {
            return Err(ProfileIdError::InvalidCharacter);
        }
        // Seuls des caractères ASCII restent : la longueur en octets est celle en caractères.
        if text.len() > Self::MAX_LEN {
            return Err(ProfileIdError::TooLong);
        }
        if text.starts_with('-') || text.ends_with('-') {
            return Err(ProfileIdError::EdgeHyphen);
        }
        if is_reserved(text) {
            return Err(ProfileIdError::ReservedName);
        }
        Ok(Self(text.to_owned()))
    }
}

impl fmt::Display for ProfileId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

const fn is_allowed_byte(byte: u8) -> bool {
    byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'
}

fn is_reserved(text: &str) -> bool {
    RESERVED_NAMES.contains(&text)
        || RESERVED_PORT_PREFIXES.iter().any(|prefix| {
            text.strip_prefix(prefix)
                .is_some_and(|rest| rest.len() == 1 && rest.bytes().all(|b| b.is_ascii_digit()))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_accept_id_when_lowercase_letters_digits_and_inner_hyphens() {
        // Arrange
        let text = "profil-1";

        // Act
        let id = text.parse::<ProfileId>();

        // Assert
        assert!(id.is_ok());
    }

    #[test]
    fn should_accept_id_when_exactly_32_characters() {
        // Arrange
        let text = "a".repeat(ProfileId::MAX_LEN);

        // Act
        let id = text.parse::<ProfileId>();

        // Assert
        assert!(id.is_ok());
    }

    #[test]
    fn should_reject_id_when_empty() {
        // Arrange
        let text = "";

        // Act
        let id = text.parse::<ProfileId>();

        // Assert
        assert_eq!(id, Err(ProfileIdError::Empty));
    }

    #[test]
    fn should_reject_id_when_longer_than_32_characters() {
        // Arrange
        let text = "a".repeat(ProfileId::MAX_LEN + 1);

        // Act
        let id = text.parse::<ProfileId>();

        // Assert
        assert_eq!(id, Err(ProfileIdError::TooLong));
    }

    #[test]
    fn should_reject_id_when_uppercase_letter() {
        // Arrange
        let text = "Melvyn";

        // Act
        let id = text.parse::<ProfileId>();

        // Assert
        assert_eq!(id, Err(ProfileIdError::InvalidCharacter));
    }

    #[test]
    fn should_reject_id_when_accented_letter() {
        // Arrange
        let text = "élise";

        // Act
        let id = text.parse::<ProfileId>();

        // Assert
        assert_eq!(id, Err(ProfileIdError::InvalidCharacter));
    }

    #[test]
    fn should_reject_id_when_path_separator() {
        // Arrange
        let text = "a\\b";

        // Act
        let id = text.parse::<ProfileId>();

        // Assert
        assert_eq!(id, Err(ProfileIdError::InvalidCharacter));
    }

    #[test]
    fn should_reject_id_when_dot() {
        // Arrange
        let text = "..";

        // Act
        let id = text.parse::<ProfileId>();

        // Assert
        assert_eq!(id, Err(ProfileIdError::InvalidCharacter));
    }

    #[test]
    fn should_reject_id_when_leading_hyphen() {
        // Arrange
        let text = "-melvyn";

        // Act
        let id = text.parse::<ProfileId>();

        // Assert
        assert_eq!(id, Err(ProfileIdError::EdgeHyphen));
    }

    #[test]
    fn should_reject_id_when_trailing_hyphen() {
        // Arrange
        let text = "melvyn-";

        // Act
        let id = text.parse::<ProfileId>();

        // Assert
        assert_eq!(id, Err(ProfileIdError::EdgeHyphen));
    }

    #[test]
    fn should_reject_id_when_windows_reserved_name() {
        // Arrange
        let text = "con";

        // Act
        let id = text.parse::<ProfileId>();

        // Assert
        assert_eq!(id, Err(ProfileIdError::ReservedName));
    }

    #[test]
    fn should_reject_id_when_reserved_com_port_name() {
        // Arrange
        let text = "com1";

        // Act
        let id = text.parse::<ProfileId>();

        // Assert
        assert_eq!(id, Err(ProfileIdError::ReservedName));
    }

    #[test]
    fn should_accept_id_when_port_prefix_is_followed_by_letters() {
        // Arrange
        let text = "compta";

        // Act
        let id = text.parse::<ProfileId>();

        // Assert
        assert!(id.is_ok());
    }

    #[test]
    fn should_return_original_text_when_read_as_str() {
        // Arrange
        let id: ProfileId = "maman".parse().expect("identifiant de test valide");

        // Act
        let text = id.as_str();

        // Assert
        assert_eq!(text, "maman");
    }

    #[test]
    fn should_display_original_text_when_formatted() {
        // Arrange
        let id: ProfileId = "melvyn".parse().expect("identifiant de test valide");

        // Act
        let text = id.to_string();

        // Assert
        assert_eq!(text, "melvyn");
    }
}
