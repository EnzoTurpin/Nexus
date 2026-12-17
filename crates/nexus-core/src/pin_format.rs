//! Format d'un PIN (ADR-0013) : de 4 à 8 chiffres.
//!
//! Le blocage après des erreurs ([`pin_attempt`](crate::pin_attempt)) rend inutile un PIN plus
//! long ; un format simple se tape vite, y compris par Maman.

/// Nombre minimal de chiffres.
pub const PIN_MIN_DIGITS: usize = 4;
/// Nombre maximal de chiffres.
pub const PIN_MAX_DIGITS: usize = 8;

/// Raison du refus d'un PIN.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PinFormatError {
    #[error("PIN trop court")]
    TooShort,
    #[error("PIN trop long")]
    TooLong,
    #[error("PIN avec autre chose que des chiffres")]
    NotDigits,
}

/// Vérifie qu'un PIN compte de 4 à 8 chiffres ASCII.
///
/// # Errors
///
/// [`PinFormatError`] selon la règle enfreinte ; le PIN n'apparaît jamais dans l'erreur.
pub fn check_pin_format(pin: &str) -> Result<(), PinFormatError> {
    if !pin.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(PinFormatError::NotDigits);
    }
    if pin.len() < PIN_MIN_DIGITS {
        return Err(PinFormatError::TooShort);
    }
    if pin.len() > PIN_MAX_DIGITS {
        return Err(PinFormatError::TooLong);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_accept_pin_when_four_digits() {
        // Arrange
        let pin = "0000";

        // Act
        let result = check_pin_format(pin);

        // Assert
        assert_eq!(result, Ok(()));
    }

    #[test]
    fn should_accept_pin_when_eight_digits() {
        // Arrange
        let pin = "12345678";

        // Act
        let result = check_pin_format(pin);

        // Assert
        assert_eq!(result, Ok(()));
    }

    #[test]
    fn should_reject_pin_when_three_digits() {
        // Arrange
        let pin = "123";

        // Act
        let result = check_pin_format(pin);

        // Assert
        assert_eq!(result, Err(PinFormatError::TooShort));
    }

    #[test]
    fn should_reject_pin_when_nine_digits() {
        // Arrange
        let pin = "123456789";

        // Act
        let result = check_pin_format(pin);

        // Assert
        assert_eq!(result, Err(PinFormatError::TooLong));
    }

    #[test]
    fn should_reject_pin_when_letter() {
        // Arrange
        let pin = "12a4";

        // Act
        let result = check_pin_format(pin);

        // Assert
        assert_eq!(result, Err(PinFormatError::NotDigits));
    }

    #[test]
    fn should_reject_pin_when_non_ascii_digit() {
        // Arrange
        let pin = "١٢٣٤";

        // Act
        let result = check_pin_format(pin);

        // Assert
        assert_eq!(result, Err(PinFormatError::NotDigits));
    }
}
